/** Merchant goals share the versioned Manifest, content-language inheritance and existing visual/coding round trip. */
import { useState } from "react";
import { render, screen, fireEvent, within } from "@testing-library/react";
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
import type { RequestFn } from "../../src/admin/shell/studio-types";
import { appCapabilityWords } from "../../src/shared/i18n/app-capability-i18n";
import capabilities from "../../../fixtures/app-capabilities.json";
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

const refuse = (refusal: {
  detail: string;
  status: number;
  pointer: string | null;
  kind: string;
}) =>
  responseError(refusal.detail, refusal.status, {
    kind: refusal.kind,
    pointer: refusal.pointer ?? undefined,
  });
const text = (locale: string, key: keyof typeof appCapabilityWords) =>
  appCapabilityWords[key][
    { "en-GB": 0, "de-DE": 1, "fr-FR": 2, "es-ES": 3 }[locale]!
  ];
/** The panel over a draft, with the server's exported answers behind it. */
function capabilityPanel(
  request: RequestFn,
  draft: unknown,
  latest: (manifest: Manifest) => void,
) {
  function Harness() {
    const [m, set] = useState(draft as Manifest);
    latest(m);
    return (
      <LocaleProvider>
        <ContentLanguage locales={["en-GB"]} mainLocale="en-GB">
          <AppCapabilityEditor manifest={m} onChange={set} request={request} />
        </ContentLanguage>
      </LocaleProvider>
    );
  }
  return render(<Harness />);
}
const loaded = () =>
  screen.findByText("app.returns_workspace.save_entries", {
    selector: "strong",
  });
const save = (name: string) =>
  within(
    screen
      .getByText("app.returns_workspace.save_entries", { selector: "strong" })
      .closest("article > div") as HTMLElement,
  ).getByRole("button", { name });

it("adds a capability to the draft, updates it later and keeps the merchant's wording", async () => {
  let latest: Manifest;
  const answers: Record<string, unknown> = {
    "/api/apps/capability-inventory": capabilities.inventory,
    "/api/apps/capability-contracts/to-manifest-action": capabilities.projected,
    "/api/apps/capability-contracts/merge-action": capabilities.merged,
  };
  const request = vi.fn(async (path: string, _body?: unknown) => {
    if (!answers[path]) throw new Error(`unexpected ${path}`);
    return answers[path];
  });
  const view = capabilityPanel(
    request as RequestFn,
    capabilities.draft,
    (m) => (latest = m),
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Load contract inventory" }),
  );
  await loaded();
  // Overlaps name their reason and everyone involved; built-in modules are listed in the system index.
  expect(screen.getByText("Some apps offer the same thing")).toBeTruthy();
  expect(
    screen.getAllByText("Same inputs, results and effects").length,
  ).toBeGreaterThan(0);
  expect(screen.getAllByText("app.returns_copy").length).toBeGreaterThan(0);
  expect(screen.getAllByText(/^Only described in the package: /)).toHaveLength(
    2,
  );
  expect(screen.queryByText(/binding_only|undeclared_tool_facts/)).toBeNull();
  expect(screen.queryByText("checkout.purchase")).toBeNull();

  fireEvent.click(save("Add as manifest action"));
  await screen.findByText(/Projected contract action save_entries/);
  const contract = capabilities.inventory.apps
    .find((app) => app.appId === "returns_workspace")!
    .contracts.find((c) => c.id === "app.returns_workspace.save_entries");
  expect(request).toHaveBeenLastCalledWith(
    "/api/apps/capability-contracts/to-manifest-action",
    { contract, manifest: capabilities.draft },
  );
  expect(latest!.actions).toEqual([capabilities.projected.action]);
  expect(latest!.id).toBe("returns_draft");
  view.unmount();

  // The same capability on a draft whose author changed text, rights and inputs.
  capabilityPanel(
    request as RequestFn,
    capabilities.edited,
    (m) => (latest = m),
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Load contract inventory" }),
  );
  await loaded();
  fireEvent.click(save("Update the action in the draft"));
  expect(
    (await screen.findByText(/preserving 2 customized fields/)).textContent,
  ).toContain("your draft was kept: inputSchema.");
  expect(request).toHaveBeenLastCalledWith(
    "/api/apps/capability-contracts/merge-action",
    { contract, manifest: capabilities.edited },
  );
  expect(latest!.actions).toEqual(capabilities.edited.actions);
});

it("shows each refusal of the server in the merchant's language and leaves the draft alone", async () => {
  const fallbacks = [400, 409].map(
    (status) => responseError("unknown reason", status).message,
  );
  try {
    for (const locale of ["en-GB", "de-DE", "fr-FR", "es-ES"]) {
      localStorage.setItem("rac-locale", locale);
      const messages = new Set<string>();
      for (const refusal of Object.values(capabilities.refusals)) {
        let latest: Manifest;
        const request = vi.fn(async (path: string) => {
          if (path === "/api/apps/capability-inventory")
            return capabilities.inventory;
          throw refuse(refusal);
        });
        const view = capabilityPanel(
          request as RequestFn,
          capabilities.draft,
          (m) => (latest = m),
        );
        fireEvent.click(
          screen.getByRole("button", { name: text(locale, "contractsLoad") }),
        );
        await loaded();
        fireEvent.click(save(text(locale, "contractsAddAction")));
        const shown = (await screen.findByRole("alert")).textContent!;
        expect(shown).not.toContain(refusal.detail);
        expect(fallbacks).not.toContain(shown);
        messages.add(shown);
        expect(latest!).toEqual(capabilities.draft);
        view.unmount();
      }
      expect(messages.size).toBe(3);
    }
  } finally {
    localStorage.setItem("rac-locale", "en-GB");
  }
});
