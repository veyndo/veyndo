/** Real editors exercise selection, granular access, dependency confirmation and stale deletion failure. */
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import AutomationDelete from "../../../components/marketing/ui/admin/automation/AutomationDelete";
import AutomationView from "../../../components/marketing/ui/admin/automation/AutomationView";
import SalesChannelsWorkspace from "../../../components/marketing/ui/admin/channels/SalesChannelsWorkspace";
import { localDate } from "../../../components/marketing/ui/admin/automation/PromotionSchedule";
const rule = {
  id: "eligible",
  revision: 2,
  data: {
    name: { "en-GB": "Eligible carts" },
    active: true,
    condition: { type: "alwaysValid" },
  },
};
const channel = {
  id: "default",
  revision: 1,
  data: {
    name: { "en-GB": "Main shop" },
    kind: "storefront",
    active: true,
    locales: ["en-GB"],
    productIds: [],
  },
};
it("opens the persisted main channel for editing and pausing while protecting deletion", async () => {
  const user = userEvent.setup();
  const request = vi.fn(async (path: string) =>
    path === "/api/automation"
      ? { channels: [channel] }
      : path === "/api/merchant/commerce"
        ? { data: { mainLocale: "en-GB", locales: ["en-GB"] } }
        : path === "/api/auth/access"
          ? { permissions: ["settings.write", "automation.manage"] }
          : { elements: [] },
  );
  render(
    <LocaleProvider>
      <SalesChannelsWorkspace
        request={request}
        workspace="shop"
        onTeam={vi.fn()}
      />
    </LocaleProvider>,
  );
  await screen.findByRole("heading", { name: "Main shop" });
  await user.click(screen.getByRole("button", { name: /Manage channel/ }));
  expect(screen.getByLabelText("Channel name")).toHaveValue("Main shop");
  expect(
    screen.getByRole("button", { name: "Deactivate channel" }),
  ).toBeEnabled();
  expect(
    screen.queryByRole("button", { name: "Delete" }),
  ).not.toBeInTheDocument();
});
it("opens existing rules immediately and honors granular automation.manage for custom roles", async () => {
  const user = userEvent.setup();
  const request = vi.fn(async (path: string) =>
    path === "/api/automation"
      ? {
          rules: [rule],
          flows: [],
          channels: [channel],
          promotions: [],
          jobs: [],
        }
      : path === "/api/auth/access"
        ? { permissions: ["settings.write", "automation.manage"] }
        : path === "/store-api/context"
          ? { mainLocale: "en-GB", availableLocales: ["en-GB"] }
          : path === "/api/automation/catalog"
            ? {
                conditions: ["alwaysValid"],
                events: ["order.placed"],
                fields: [],
                apps: [],
              }
            : { elements: [] },
  );
  render(
    <LocaleProvider>
      <AutomationView request={request} role="custom" />
    </LocaleProvider>,
  );
  await waitFor(() =>
    expect(screen.getByLabelText("Title")).toHaveValue("Eligible carts"),
  );
  expect(screen.getByRole("button", { name: "Delete" })).toBeEnabled();
  await user.type(screen.getByLabelText("Search definitions"), "nothing");
  expect(
    screen.queryByRole("button", { name: /Eligible carts/ }),
  ).not.toBeInTheDocument();
});
it("displays canonical kernel lifecycle triggers and the non-bypass guarantee from the catalog", async () => {
  const request = vi.fn(async (path: string) =>
    path === "/api/automation"
      ? {
          rules: [rule],
          flows: [],
          channels: [channel],
          promotions: [],
          jobs: [],
        }
      : path === "/api/auth/access"
        ? { permissions: ["automation.manage"] }
        : path === "/store-api/context"
          ? { mainLocale: "en-GB", availableLocales: ["en-GB"] }
          : path === "/api/automation/catalog"
            ? {
                conditions: ["alwaysValid"],
                events: ["order.placed"],
                fields: [],
                apps: [],
                kernelBridge: {
                  mandatoryAuthority: "veyndo_kernel",
                  flowsCanBypassObligations: false,
                },
                kernelLifecycleEvents: [
                  {
                    event: "kernel.eis.bind_agreement",
                    verb: "bind_agreement",
                    group: "binding",
                    mutating: true,
                    riskLevel: "high",
                    requiresConfirmation: true,
                    mandatoryAuthority: true,
                    flowsCanBypassObligations: false,
                    automationRole: "post_commit_reaction_only",
                  },
                  {
                    event: "kernel.eis.inspect_model",
                    verb: "inspect_model",
                    group: "read",
                    mutating: false,
                    riskLevel: "low",
                    requiresConfirmation: false,
                    mandatoryAuthority: true,
                    flowsCanBypassObligations: false,
                    automationRole: "read_condition_only",
                  },
                ],
              }
            : { elements: [] },
  );
  render(
    <LocaleProvider>
      <AutomationView request={request} role="custom" />
    </LocaleProvider>,
  );
  await waitFor(() =>
    expect(screen.getByText("Kernel lifecycle triggers")).toBeInTheDocument(),
  );
  expect(
    screen.getByText(
      "Flows and rules react only after committed kernel transitions and can never bypass mandatory obligations.",
    ),
  ).toBeInTheDocument();
  expect(screen.getByText("kernel.eis.bind_agreement")).toBeInTheDocument();
  expect(screen.getByText(/Post-commit reaction/)).toBeInTheDocument();
  expect(screen.getByText(/Read condition/)).toBeInTheDocument();
});
it("checks the current Flow draft without saving or reloading and clears stale feedback", async () => {
  const user = userEvent.setup();
  const draft = {
    ...rule,
    id: "notify",
    data: {
      ...rule.data,
      name: { "en-GB": "Notify purchaser" },
      event: "order.placed",
      action: "note",
    },
  };
  const request = vi.fn(
    async (path: string, _body?: unknown, _method?: string) => {
      if (path === "/api/automation")
        return {
          rules: [rule],
          flows: [draft],
          channels: [],
          promotions: [],
          jobs: [],
        };
      if (path === "/api/auth/access")
        return { permissions: ["automation.manage"] };
      if (path === "/store-api/context")
        return { mainLocale: "en-GB", availableLocales: ["en-GB"] };
      if (path === "/api/automation/catalog")
        return {
          conditions: ["alwaysValid"],
          events: ["order.placed"],
          fields: [],
          apps: [],
        };
      if (path === "/api/automation/flows/notify/validate")
        return { valid: true, saved: false, revision: 2 };
      return { elements: [] };
    },
  );
  render(
    <LocaleProvider>
      <AutomationView request={request} role="custom" />
    </LocaleProvider>,
  );
  await screen.findByRole("button", { name: /Eligible carts/ });
  await user.click(screen.getByRole("button", { name: "Event flows" }));
  await waitFor(() =>
    expect(screen.getByLabelText("Title")).toHaveValue("Notify purchaser"),
  );
  request.mockClear();
  await user.click(screen.getByRole("button", { name: "Check draft" }));
  expect(
    await screen.findByText("Draft checked. Nothing was saved."),
  ).toBeVisible();
  expect(request).toHaveBeenCalledExactlyOnceWith(
    "/api/automation/flows/notify/validate",
    { revision: 2, data: draft.data },
    "POST",
  );
  await user.type(screen.getByLabelText("Title"), " updated");
  expect(
    screen.queryByText("Draft checked. Nothing was saved."),
  ).not.toBeInTheDocument();
});
it("checks references before confirmation and never submits a blocked deletion", async () => {
  const user = userEvent.setup(),
    deleted = vi.fn();
  const request = vi.fn(async () => ({
    dependencies: [
      {
        kind: "flows",
        id: "fulfill",
        count: 1,
        name: { "en-GB": "Fulfillment" },
      },
    ],
    blocked: true,
  }));
  render(
    <LocaleProvider>
      <AutomationDelete
        request={request}
        kind="rules"
        id="eligible"
        revision={2}
        disabled={false}
        onDeleted={deleted}
      />
    </LocaleProvider>,
  );
  await user.click(screen.getByRole("button", { name: "Delete" }));
  expect(await screen.findByRole("dialog")).toHaveTextContent("Still in use");
  expect(
    screen.getAllByRole("button", { name: "Delete" }).at(-1),
  ).toBeDisabled();
  expect(deleted).not.toHaveBeenCalled();
  expect(request).toHaveBeenCalledTimes(1);
});
it("requires explicit confirmation, sends the revision once and keeps failures visible", async () => {
  const user = userEvent.setup(),
    deleted = vi.fn();
  const request = vi.fn(async (_p: string, body?: unknown) => {
    if (body) throw new Error("Configuration revision changed");
    return { dependencies: [], blocked: false };
  });
  render(
    <LocaleProvider>
      <AutomationDelete
        request={request}
        kind="flows"
        id="fulfill"
        revision={4}
        disabled={false}
        onDeleted={deleted}
      />
    </LocaleProvider>,
  );
  await user.click(screen.getByRole("button", { name: "Delete" }));
  expect(request).toHaveBeenCalledTimes(1);
  await user.click(screen.getAllByRole("button", { name: "Delete" }).at(-1)!);
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Configuration revision changed",
  );
  expect(request).toHaveBeenCalledWith(
    "/api/automation/flows/fulfill",
    { revision: 4 },
    "DELETE",
  );
  expect(deleted).not.toHaveBeenCalled();
  expect(screen.getByRole("dialog")).toBeInTheDocument();
});
it("removes only after a successful response", async () => {
  const user = userEvent.setup(),
    deleted = vi.fn(),
    request = vi.fn(async (_p: string, body?: unknown) =>
      body ? { deleted: true } : { dependencies: [] },
    );
  render(
    <LocaleProvider>
      <AutomationDelete
        request={request}
        kind="promotions"
        id="coupon"
        revision={1}
        disabled={false}
        onDeleted={deleted}
      />
    </LocaleProvider>,
  );
  await user.click(screen.getByRole("button", { name: "Delete" }));
  await user.click(screen.getAllByRole("button", { name: "Delete" }).at(-1)!);
  await waitFor(() => expect(deleted).toHaveBeenCalledTimes(1));
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(localDate(null)).toBe("");
  expect(localDate("bad")).toBe("");
  expect(localDate("2026-10-06T10:30:00Z")).toMatch(/^2026-10-06T\d{2}:30$/);
});
it("keeps imported coupon activation review explicit in its normal native editor", async () => {
  const { default: PromotionSchedule } =
    await import("../../../components/marketing/ui/admin/automation/PromotionSchedule");
  const update = vi.fn();
  render(
    <PromotionSchedule
      data={{
        sourceImport: {
          source: "woocommerce",
          sourceId: "old-coupon",
          activationReviewed: false,
        },
      }}
      update={update}
    />,
    { wrapper: LocaleProvider },
  );
  const checkbox = screen.getByRole("checkbox", {
    name: "I reviewed the mapped conditions and remaining uses",
  });
  expect(checkbox).not.toBeChecked();
  await userEvent.setup().click(checkbox);
  expect(update).toHaveBeenCalledWith(
    "sourceImport",
    expect.objectContaining({
      activationReviewed: true,
      sourceId: "old-coupon",
    }),
  );
});
