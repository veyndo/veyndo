/** The Studio states every reason the server gives for a model without a plan, reports what a plan cannot offer, and binds only the apps a merchant chooses. */
import { readFileSync } from "node:fs";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import ModularCommerceManager from "../../../components/orders/ui/admin/modular/ModularCommerceManager";
import { usePlanText } from "../../../components/orders/ui/admin/modular/plan-i18n";
import { createStudioRequest } from "../../src/admin/shell/requests";
import { LocaleProvider } from "../../src/shared/i18n/i18n";

afterEach(() => {
  localStorage.setItem("rac-locale", "en-GB");
  vi.unstubAllGlobals();
});

const models = [
  {
    id: "fleet-a",
    version: "1.0.0",
    source: "custom",
    offerPlan: {
      authority: "declared_model",
      lines: [{ lineId: "fee", commitment: "deliver" }],
    },
  },
];
const packages = [
  {
    id: "slack",
    version: "1.1.0",
    active: true,
    manifest: {
      name: { en: "Slack Notifications", de: "Slack Benachrichtigungen" },
    },
  },
  {
    id: "erp_handoff",
    version: "1.0.0",
    active: false,
    manifest: { name: { en: "ERP handoff" } },
  },
];
const reasons = [
  {
    code: "missing_capability",
    capabilityId: "app.slack",
    message: "the bound app 'slack' is installed but not active",
  },
  {
    code: "version_conflict",
    capabilityId: "pricing.metering",
    message: "installed is 1.0.0",
    requiredBy: "fleet-a",
  },
];
function show(request: unknown) {
  return render(
    <LocaleProvider>
      <ModularCommerceManager request={request as never} />
    </LocaleProvider>,
  );
}

it("shows every reason of a refused plan as the server's answer states it", async () => {
  // The real transport of the Studio, so the reasons survive the way from the wire to the view.
  vi.stubGlobal(
    "fetch",
    vi.fn(async (path: string) => {
      const refused = path.includes("/api/merchant/commerce/tasks/");
      const body = refused
        ? {
            errors: [
              {
                detail: "fleet-a@1.0.0 cannot run in this shop",
                status: 409,
                kind: "conflict",
                reasons,
              },
            ],
          }
        : path === "/store-api/commerce/models"
          ? { models }
          : {};
      return new Response(JSON.stringify(body), {
        status: refused ? 409 : 200,
        headers: { "Content-Type": "application/json" },
      });
    }),
  );
  show(createStudioRequest("token", "demo", "en-GB"));
  fireEvent.click(
    await screen.findByRole("button", { name: "Generate TaskSpec plan" }),
  );
  const notice = await screen.findByRole("alert");
  expect(notice.textContent).toContain(
    "This model cannot run in this shop yet",
  );
  const items = [...notice.querySelectorAll("li")].map(
    (item) => item.textContent,
  );
  expect(items).toHaveLength(2);
  expect(items[0]).toContain("app.slack is not available here.");
  expect(items[0]).toContain("installed but not active");
  expect(items[1]).toContain("pricing.metering is available only in a version");
  expect(items[1]).toContain("Needed by fleet-a.");
  // One explanation, not a second general one beside it.
  expect(screen.getAllByRole("alert")).toHaveLength(1);
});

it("binds exactly the chosen apps and reports what the plan cannot offer", async () => {
  const request = vi.fn(
    async (path: string, body?: Record<string, unknown>) => {
      if (path === "/store-api/commerce/models") return { models };
      if (path === "/api/apps") return { packages, mainLocale: "en-GB" };
      if (path.endsWith("/compile") && body?.previewOnly)
        return {
          reviewedDigest: "reviewed",
          missingBindings: ["app.slack.post_order"],
          surfaces: [],
        };
      return {};
    },
  );
  show(request);
  fireEvent.click(await screen.findByRole("checkbox", { name: /fleet-a/ }));
  const slack = await screen.findByRole("checkbox", {
    name: "Slack Notifications 1.1.0",
  });
  const erp = screen.getByRole("checkbox", {
    name: "ERP handoff 1.0.0 (inactive)",
  });
  expect((erp as HTMLInputElement).disabled).toBe(true);
  fireEvent.change(screen.getByLabelText("Model ID"), {
    target: { value: "fleet" },
  });
  const compiled = () =>
    request.mock.calls
      .filter(([path]) => path.endsWith("/compile"))
      .map(([, body]) => body);
  const review = () =>
    fireEvent.click(
      screen.getByRole("button", { name: "Generate and review" }),
    );
  review();
  await waitFor(() => expect(compiled()).toHaveLength(1));
  expect(compiled()[0]).not.toHaveProperty("bindApps");
  expect(
    await screen.findByText(
      /nothing in this shop can run it: app\.slack\.post_order/,
    ),
  ).toBeTruthy();
  fireEvent.click(slack);
  // Another set of apps is another plan: it is reviewed again before it can be published.
  expect(
    screen.queryByRole("button", { name: "Publish combined offer" }),
  ).toBeNull();
  review();
  await waitFor(() => expect(compiled()).toHaveLength(2));
  expect(compiled()[1]).toMatchObject({
    bindApps: [{ app: "slack" }],
    previewOnly: true,
  });
});

it("explains every code the resolver can state, in all four languages", () => {
  const source = ["capability_contract", "resolved_plan"]
    .map((file) => readFileSync(`../crates/host/src/${file}.rs`, "utf8"))
    .join("\n");
  const codes = new Set(
    [...source.matchAll(/ResolutionConflict::new\(\s*"(\w+)"/g)].map(
      (match) => match[1],
    ),
  );
  expect(codes.size).toBeGreaterThan(5);
  const seen: string[][] = [];
  function Words() {
    const { reason } = usePlanText();
    const unknown = reason("a code this version does not know", "x");
    const known = [...codes].map((code) => reason(code, "x"));
    expect(known).not.toContain(unknown);
    seen.push([...known, unknown]);
    return null;
  }
  for (const locale of ["en-GB", "de-DE", "fr-FR", "es-ES"]) {
    localStorage.setItem("rac-locale", locale);
    render(
      <LocaleProvider>
        <Words />
      </LocaleProvider>,
    ).unmount();
  }
  expect(seen).toHaveLength(4);
  for (const line of seen) expect(new Set(line).size).toBe(line.length);
  expect(new Set(seen.map((line) => line[0])).size).toBe(4);
});
