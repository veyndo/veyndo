/** Actual Studio composition navigates lazy workspaces with explicit synthetic HTTP contracts. */
import { act, render, screen, within, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { reportMerchantSessionFailure } from "../../src/shared/api/merchant-session";
import Merchant from "../../src/admin/shell/Merchant";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import { ownerRights, overview, providers, session } from "./fixtures";
const rights = ownerRights;
function api(path: string) {
  const pathname = path.split("?")[0];
  const replies: Record<string, unknown> = {
    "/api/studio/workspace": {
      revision: 0,
      data: { areas: [], active: "", goals: [] },
      versions: [],
    },
    "/api/agent/tasks": { tasks: [] },
    "/api/merchant/site/context": {
      channels: [],
      locales: ["en-GB"],
      mainLocale: "en-GB",
      installed: [],
      catalogue: { elements: [], hasMore: false, nextCursor: null },
    },
    "/api/pos/channels": { channels: [], mainLocale: "en-GB" },
    "/api/agent-payments": {
      policies: [],
      agents: [],
      payments: [],
      approvals: [],
      credentialMethods: [],
    },
    "/api/b2b/companies": { companies: [] },
    "/api/b2b/quotes": { quotes: [] },
    "/api/b2b/configuration": {
      mainLocale: "en-GB",
      locales: ["en-GB"],
      features: { enabled: true },
      currencies: { defaultCurrency: "EUR" },
      shipping: [],
      payments: [],
    },
    "/health": {},
    "/api/auth/access": { permissions: rights, available: rights },
    "/api/environments": { environments: [], releases: [] },
    "/api/agent/providers": providers,
    "/api/merchant/overview": overview,
    "/api/agent/conversations": { conversations: [] },
    "/api/auth/session": session,
    "/api/apps/surfaces": { surfaces: [] },
    "/api/merchant/orders": { elements: [], nextCursor: null },
    "/api/merchant/order-state-machine": {
      data: { states: [] },
      revision: 1,
      mainLocale: "en-GB",
    },
    "/api/merchant/customers": { elements: [], nextCursor: null },
    "/api/merchant/customer-groups": { elements: [], mainLocale: "en-GB" },
    "/api/search/product": { elements: [] },
    "/api/merchant/products": { elements: [], nextCursor: null },
    "/api/merchant/categories": { elements: [] },
    "/store-api/checkout/options": {
      countries: ["DE"],
      payments: [],
      shipping: [],
    },
    "/api/intelligence": { pairs: [], hypotheses: [] },
    "/api/knowledge/sources": { elements: [], nextCursor: null },
    "/api/apps": { packages: [] },
    "/api/developer": {
      builds: [],
      providers,
      locales: ["en-GB", "de-DE", "es-ES", "fr-FR"],
      mainLocale: "en-GB",
    },
    "/api/workspace/roles": {
      elements: [],
      mainLocale: "en-GB",
      locales: ["en-GB"],
    },
    "/store-api/context": { mainLocale: "en-GB", availableLocales: ["en-GB"] },
    "/api/workspace/members": { members: [], invitations: [] },
    "/store-api/countries": {
      countries: [],
      enabled: ["DE"],
      locales: ["en-GB", "de-DE", "es-ES", "fr-FR"],
      mainLocale: "en-GB",
    },
    "/api/settings/master-data": {
      revision: 1,
      data: {
        name: "Unit shop",
        address: "Synthetic street",
        taxId: "FIXTURE",
      },
    },
    "/api/merchant/commerce": {
      revision: 1,
      data: {
        mainLocale: "en-GB",
        locales: ["en-GB", "de-DE", "es-ES", "fr-FR"],
        countries: ["DE"],
        taxes: [],
        shipping: [],
        payments: [],
      },
    },
    "/api/automation/catalog": {
      conditions: ["alwaysValid", "cartCartAmount"],
      fields: [],
      events: ["order.placed"],
      apps: [],
    },
    "/api/automation": {
      rules: [],
      promotions: [],
      flows: [],
      channels: [],
      jobs: [],
    },
    "/api/auth/permission-catalog": { permissions: [] },
    "/api/auth/roles": { roles: [] },
    "/api/auth/keys": { keys: [] },
    "/api/auth/sessions": { sessions: [] },
    "/api/knowledge/documents": { elements: [], nextCursor: null },
  };
  if (!(pathname in replies))
    throw new Error(`Unspecified Studio fixture: ${path}`);
  return replies[pathname];
}
it("navigates every merchant workspace without duplicating registry requests", async () => {
  sessionStorage.setItem("rac-user-token", "unit-token");
  sessionStorage.setItem("rac-user-workspace", "unit-shop");
  const fetcher = vi.fn(async (path: string) => ({
    ok: true,
    status: 200,
    json: async () => api(path),
  }));
  vi.stubGlobal("fetch", fetcher);
  render(<Merchant onChanged={async () => {}} onExit={() => {}} />, {
    wrapper: LocaleProvider,
  });
  await waitFor(() =>
    expect(
      fetcher.mock.calls.some(([path]) => path === "/api/merchant/overview"),
    ).toBe(true),
  );
  const navigation = screen.getByRole("navigation", {
    name: "Veyndo Studio",
  });
  const user = userEvent.setup();
  // The B2B group is collapsed until opened; its entries are part of the navigation too.
  await user.click(navigation.querySelector("summary")!);
  const buttons = within(navigation).getAllByRole("button");
  expect(buttons.length).toBe(28);
  for (const button of buttons) {
    await user.click(button);
    await waitFor(() => expect(button).toHaveAttribute("aria-current", "page"));
    await waitFor(
      () =>
        expect(
          document.querySelector('.studio-content > [role="status"]'),
          `Workspace ${button.textContent?.trim()} must finish its lazy import`,
        ).toBeNull(),
      { timeout: 5000 },
    );
    expect(screen.getByRole("main").textContent?.trim()).not.toBe("");
  }
  expect(
    fetcher.mock.calls.filter(([path]) => path === "/api/apps/surfaces"),
  ).toHaveLength(1);
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  // Wait for the real ready condition, not a 1s cold-import assumption. The
  // instrumented runner still has a bounded 5s per import and 20s total budget;
  // this functional navigation test is not a latency benchmark.
}, 20_000);
it("keeps merchant credentials absent when signed out and shows a login path", async () => {
  const fetcher = vi.fn(async (path: string, _init?: RequestInit) => {
    if (path === "/health" || path === "/api/apps/surfaces")
      return {
        ok: true,
        status: 200,
        json: async () => (path === "/health" ? {} : { surfaces: [] }),
      };
    throw new Error("Protected request while signed out");
  });
  vi.stubGlobal("fetch", fetcher);
  render(<Merchant onChanged={async () => {}} onExit={() => {}} />, {
    wrapper: LocaleProvider,
  });
  expect(screen.queryByRole("navigation")).not.toBeInTheDocument();
  expect(
    screen.getByRole("heading", { name: "Sign in to Studio" }),
  ).toBeVisible();
  await waitFor(() => expect(location.hash).toBe("#login"));
  expect(
    fetcher.mock.calls.every(([path]) =>
      ["/health", "/api/auth/recovery"].includes(String(path)),
    ),
  ).toBe(true);
  expect(
    fetcher.mock.calls.every(
      ([, init]) =>
        !(init?.headers as Record<string, string> | undefined)?.Authorization,
    ),
  ).toBe(true);
});

it("opens a blocking login overlay on the current workspace after product authentication expires", async () => {
  sessionStorage.setItem("rac-user-token", "unit-token");
  let expired = false;
  vi.stubGlobal(
    "fetch",
    vi.fn(async (path: string) => ({
      ok: !(expired && path.startsWith("/api/merchant/products")),
      status: expired && path.startsWith("/api/merchant/products") ? 401 : 200,
      json: async () =>
        expired && path.startsWith("/api/merchant/products")
          ? {
              errors: [
                { detail: "Session or integration key expired or invalid" },
              ],
            }
          : api(path),
    })),
  );
  render(<Merchant onChanged={async () => {}} onExit={() => {}} />, {
    wrapper: LocaleProvider,
  });
  const navigation = await screen.findByRole("navigation", {
    name: "Veyndo Studio",
  });
  const user = userEvent.setup();
  await within(navigation).findByRole("button", {
    name: "Products",
  });
  await user.click(
    within(navigation).getByRole("button", { name: "Shop today" }),
  );
  await screen.findByRole("heading", { name: "Your shop, in numbers" });
  expired = true;
  await user.click(
    within(navigation).getByRole("button", { name: "Products" }),
  );
  const dialog = await screen.findByRole("dialog");
  expect(dialog).toHaveTextContent("Sign in again");
  expect(dialog).toHaveTextContent("Your unsaved changes stay on this page");
  expect(document.querySelector(".studio")).toHaveAttribute("inert");
  expect(sessionStorage.getItem("rac-user-token")).toBeNull();
  expect(within(dialog).getByRole("textbox", { name: "Email" })).toHaveValue(
    session.user.email,
  );
  expect(
    within(dialog).getByRole("textbox", { name: "Email" }),
  ).toHaveAttribute("readonly");
});

it("keeps the same chat input mounted and returns to it after the overlay login", async () => {
  history.replaceState(null, "", "/?shop=unit-shop&studio=assistant#merchant");
  sessionStorage.setItem("rac-user-token", "ui-resume-old");
  const fetcher = vi.fn(async (path: string) => ({
    ok: true,
    status: 200,
    json: async () =>
      path === "/api/auth/login"
        ? { ...session, token: "ui-resume-new" }
        : api(path),
  }));
  vi.stubGlobal("fetch", fetcher);
  render(<Merchant onChanged={async () => {}} onExit={() => {}} />, {
    wrapper: LocaleProvider,
  });
  await screen.findByRole("navigation", { name: "Veyndo Studio" });
  const user = userEvent.setup();
  await waitFor(() =>
    expect(document.querySelector(".studio-composer textarea")).not.toBeNull(),
  );
  const input = document.querySelector<HTMLTextAreaElement>(
    ".studio-composer textarea",
  )!;
  await user.type(input, "Unsubmitted private draft");
  act(() =>
    reportMerchantSessionFailure(
      "/api/merchant/products",
      { Authorization: "Bearer ui-resume-old" },
      401,
      "Session or integration key expired or invalid",
    ),
  );
  const dialog = await screen.findByRole("dialog");
  expect(input.isConnected).toBe(true);
  expect(input).toHaveValue("Unsubmitted private draft");
  await user.type(
    within(dialog).getByLabelText("Password (at least 12 characters)"),
    "synthetic-existing-password",
  );
  await user.click(within(dialog).getByRole("button", { name: "Sign in" }));
  await waitFor(() =>
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument(),
  );
  expect(document.querySelector(".studio-composer textarea")).toBe(input);
  expect(input).toHaveValue("Unsubmitted private draft");
  expect(document.querySelector(".studio")).not.toHaveAttribute("inert");
  expect(sessionStorage.getItem("rac-user-token")).toBeNull();
});

it("adapts navigation and data loading to current grants rather than the role label", async () => {
  sessionStorage.setItem("rac-user-token", "unit-token");
  let granted = ["catalog.read"];
  const fetcher = vi.fn(async (path: string) => ({
    ok: true,
    status: 200,
    json: async () =>
      path === "/api/auth/access"
        ? { permissions: granted, available: rights }
        : api(path),
  }));
  vi.stubGlobal("fetch", fetcher);
  render(<Merchant onChanged={async () => {}} onExit={() => {}} />, {
    wrapper: LocaleProvider,
  });
  await screen.findByRole("button", { name: "Products" });
  const nav = screen.getByRole("navigation", { name: "Veyndo Studio" });
  // catalog.read also opens the import centre and the member's views.
  await waitFor(() =>
    expect(within(nav).getAllByRole("button")).toHaveLength(4),
  );
  expect(
    fetcher.mock.calls.some(([p]) =>
      [
        "/api/agent/conversations",
        "/api/merchant/orders",
        "/api/developer",
      ].includes(p),
    ),
  ).toBe(false);
  granted = ["settings.read"];
  act(() => window.dispatchEvent(new Event("focus")));
  await waitFor(() =>
    expect(within(nav).queryByRole("button", { name: "Products" })).toBeNull(),
  );
  expect(
    within(nav).getByRole("button", { name: "Settings" }),
  ).toBeInTheDocument();
});
