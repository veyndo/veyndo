/** Studio personal agents: switch linking on, register and edit an agent, revoke a shopper link; read-only users see the registry without actions. */
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { StudioContext } from "../../src/admin/shell/StudioContext";
import type { StudioController } from "../../src/admin/shell/useStudioController";
import { LocaleScope } from "../../src/shared/i18n/i18n";
import PersonalAgentsRoute from "../../../components/customers/ui/admin/customers/PersonalAgentsRoute";

const overview = {
  linking: { enabled: false, revision: 2 },
  agents: [
    {
      id: "trip",
      name: "Trip planner",
      clientId: "trip-client",
      redirectUris: ["https://trip.example.test/cb"],
      identity: "web_bot_auth:trip.example.test",
      active: true,
      revision: 3,
    },
    {
      id: "deals",
      name: "Deal finder",
      clientId: "deals-client",
      redirectUris: [],
      identity: null,
      active: false,
      revision: 1,
    },
  ],
  links: [
    {
      id: "l1",
      agentName: "Trip planner",
      agentBound: true,
      status: "active",
      scopes: ["catalog", "purchase"],
      approvalMode: "always",
      customerEmail: "ana@example.test",
      purchases: 2,
      period: "week",
      spentMinor: 4990,
      leftMinor: 10,
      currency: "EUR",
      lastUsedAt: null,
    },
    {
      id: "l2",
      agentName: "Deal finder",
      agentBound: false,
      status: "revoked",
      scopes: ["catalog"],
      approvalMode: "never",
      customerId: "c-2",
      purchases: 0,
      period: "month",
      spentMinor: null,
      leftMinor: null,
      currency: null,
      lastUsedAt: null,
    },
  ],
};

function view(request: (...args: any[]) => Promise<any>, access: string[]) {
  const context = { request, access } as unknown as StudioController;
  return render(
    <LocaleScope locale="en-GB">
      <StudioContext.Provider value={context}>
        <PersonalAgentsRoute />
      </StudioContext.Provider>
    </LocaleScope>,
  );
}

it("enables linking, edits and registers agents and revokes a shopper link", async () => {
  const user = userEvent.setup();
  const request = vi.fn(async (path: string, _body?: any, _method?: string) => {
    if (path === "/api/personal-agents") return overview;
    if (path === "/api/personal-agents/links/l1/revoke")
      throw new Error("link busy");
    return {};
  });
  view(request, ["customers.read", "customers.write"]);
  expect(await screen.findByText("ana@example.test")).toBeTruthy();
  expect(screen.getByText("c-2")).toBeTruthy();
  // One agent and one link without a signature.
  expect(screen.getAllByText("Token only")).toHaveLength(2);
  // State, approval and permissions are words, never the keys of the interface.
  const [active, revoked] = [/ana@example\.test/, /c-2/].map(
    (who) => screen.getByText(who).closest("li")!.textContent,
  );
  expect(active).toContain(
    "ActivePermissions: search products, buy · Customer approves every purchase",
  );
  expect(revoked).toContain(
    "Permissions: search products · Buys within the limits without asking",
  );
  expect(revoked).toContain("Revoked");
  expect(screen.getByText("Switched off")).toBeTruthy();
  expect(document.body.textContent).not.toMatch(
    /over_limit|always|catalog\b|revoked/,
  );
  expect(
    screen.getByText("Purchases: 2 · Spent this week: €49.90 · €0.10 left"),
  ).toBeTruthy();
  // A link without a currency has no sum to name.
  expect(screen.getByText("Purchases: 0")).toBeTruthy();

  await user.click(
    screen.getByRole("switch", { name: "Let shoppers link personal agents" }),
  );
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/personal-agents/settings",
      { enabled: true, revision: 2 },
      "PUT",
    ),
  );
  expect(await screen.findByText("Saved.")).toBeTruthy();

  await user.click(screen.getByRole("button", { name: "Edit Trip planner" }));
  expect((screen.getByLabelText("Agent ID") as HTMLInputElement).disabled).toBe(
    true,
  );
  const name = screen.getByLabelText("Name");
  await user.clear(name);
  await user.type(name, "Trip planner Pro");
  await user.click(screen.getByRole("checkbox", { name: "Active" }));
  await user.click(screen.getByRole("button", { name: "Save agent" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/personal-agents/trip",
      {
        name: "Trip planner Pro",
        clientId: "trip-client",
        redirectUris: ["https://trip.example.test/cb"],
        identity: "web_bot_auth:trip.example.test",
        active: false,
        revision: 3,
      },
      "PUT",
    ),
  );

  await user.type(screen.getByLabelText("Agent ID"), "shelf");
  await user.type(screen.getByLabelText("Name"), "Shelf scout");
  await user.type(screen.getByLabelText("OAuth client ID"), "shelf-client");
  await user.type(
    screen.getByLabelText("Redirect URIs (one per line)"),
    "https://a.example.test/cb{enter}{enter} https://b.example.test/cb ",
  );
  await user.click(screen.getByRole("button", { name: "Save agent" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/personal-agents/shelf",
      {
        name: "Shelf scout",
        clientId: "shelf-client",
        redirectUris: [
          "https://a.example.test/cb",
          "https://b.example.test/cb",
        ],
        identity: null,
        active: true,
        revision: 0,
      },
      "PUT",
    ),
  );

  await user.click(screen.getByRole("button", { name: "Revoke" }));
  expect(
    await screen.findByText("That did not work: Error: link busy"),
  ).toBeTruthy();
});

it("shows the registry read-only and reports a failed load", async () => {
  view(
    vi.fn(async () => ({ ...overview, agents: [], links: [] })),
    ["customers.read"],
  );
  expect(
    await screen.findByText(/No personal agent is registered/),
  ).toBeTruthy();
  expect(screen.getByText("No shopper has linked an agent yet.")).toBeTruthy();
  expect(
    screen.getByText(/Registering agents and revoking links requires/),
  ).toBeTruthy();
  expect(screen.queryByLabelText("Agent ID")).toBeNull();
});

it("reports a failed load", async () => {
  view(
    vi.fn(async () => {
      throw new Error("offline");
    }),
    ["customers.read"],
  );
  expect(
    await screen.findByText("That did not work: Error: offline"),
  ).toBeTruthy();
});
