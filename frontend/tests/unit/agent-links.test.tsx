/** Personal agent links in the account: answer a consent request with scopes and limits, save limits, revoke, delete, and approve or decline an agent's waiting purchase. */
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { LocaleScope } from "../../src/shared/i18n/i18n";
import AgentLinks from "../../../components/customers/ui/storefront/account/AgentLinks";

const state = vi.hoisted(() => ({ api: vi.fn() }));
vi.mock("../../src/shared/api/shop-api", () => ({ shopApi: state.api }));

afterEach(() => {
  state.api.mockReset();
  history.replaceState(null, "", "/");
});

const link = {
  id: "l1",
  agentId: "travel",
  agentName: "Trip planner",
  agentBound: true,
  status: "active",
  scopes: ["catalog", "purchase"],
  revision: 5,
  linkedAt: 1764000000,
  lastUsedAt: 1764500000,
  revokedAt: null,
  purchases: 2,
  spentMinor: 12345,
  leftMinor: 7655,
  orderLimitMinor: 5000,
  period: "month",
  periodLimitMinor: null,
  currency: "EUR",
  approvalMode: "over_limit",
};
const revoked = {
  ...link,
  id: "l2",
  agentName: "Old helper",
  status: "revoked",
  lastUsedAt: null,
  currency: null,
  period: "day",
  purchases: 1,
  spentMinor: null,
  leftMinor: null,
};
const purchases = [
  {
    id: "p1",
    linkId: "l1",
    agentName: "Trip planner",
    status: "awaiting_approval",
    reason: "over_limit",
    amountMinor: 8900,
    currency: "EUR",
    summary: [{ label: "Tent", quantity: 1, totalPrice: 89 }],
    orderId: null,
    createdAt: 1764500000,
  },
  {
    id: "p2",
    linkId: "l1",
    agentName: "Trip planner",
    status: "placed",
    reason: null,
    amountMinor: 1200,
    currency: "EUR",
    summary: [],
    orderId: "o1",
    createdAt: 1764400000,
  },
  {
    id: "p3",
    linkId: "l1",
    agentName: "Trip planner",
    status: "released",
    reason: null,
    amountMinor: 3300,
    currency: "EUR",
    summary: [],
    orderId: "o2",
    createdAt: 1764300000,
  },
];

function view() {
  return render(
    <LocaleScope locale="en-GB">
      <AgentLinks customerId="c1" currency="EUR" />
    </LocaleScope>,
  );
}

it("saves limits, revokes and deletes links and decides a waiting purchase", async () => {
  const user = userEvent.setup();
  state.api.mockImplementation(async (path: string, body?: any) => {
    if (path === "/store-api/account/agent-links")
      return { links: [link, revoked], purchases };
    if (path === "/store-api/account/agent-links/purchases/p1" && !body.approve)
      throw new Error("declined twice");
    return {};
  });
  view();
  expect(await screen.findByText("Old helper")).toBeTruthy();
  expect(screen.getByText("Revoked")).toBeTruthy();
  expect(screen.getByText(/Last used/)).toBeTruthy();
  expect(screen.getByText("1 × Tent")).toBeTruthy();
  expect(screen.getByText("Ordered")).toBeTruthy();
  expect(screen.getByText("Order ended, amount free again")).toBeTruthy();
  expect(screen.getByText("Spent this month: €123.45")).toBeTruthy();
  expect(screen.getByText("€76.55 left")).toBeTruthy();
  // A link without a currency has no sum to name.
  expect(screen.getByText("Purchases: 1")).toBeTruthy();
  expect(screen.queryByText(/^Spent today/)).toBeNull();
  expect(screen.getAllByText(/ left$/)).toHaveLength(1);

  await user.click(
    screen.getByRole("radio", { name: "Ask me before every purchase" }),
  );
  const order = screen.getByLabelText("Limit per order (EUR)");
  await user.clear(order);
  await user.type(order, "75.5");
  await user.type(screen.getByLabelText("Limit per period (EUR)"), "300");
  await user.selectOptions(screen.getByLabelText("Period"), "week");
  await user.click(screen.getByRole("button", { name: "Save limits" }));
  await waitFor(() =>
    expect(state.api).toHaveBeenCalledWith(
      "/store-api/account/agent-links/l1",
      {
        revision: 5,
        controls: {
          approvalMode: "always",
          orderLimitMinor: 7550,
          periodLimitMinor: 30000,
          period: "week",
          currency: "EUR",
        },
      },
      undefined,
      "PUT",
    ),
  );

  await user.click(screen.getByRole("button", { name: "Revoke access" }));
  await waitFor(() =>
    expect(state.api).toHaveBeenCalledWith(
      "/store-api/account/agent-links/l1/revoke",
      {},
    ),
  );
  await user.click(
    screen.getAllByRole("button", { name: "Delete agent profile" })[1],
  );
  await waitFor(() =>
    expect(state.api).toHaveBeenCalledWith(
      "/store-api/account/agent-links/l2",
      undefined,
      undefined,
      "DELETE",
    ),
  );

  await user.click(screen.getByRole("button", { name: "Approve" }));
  await waitFor(() =>
    expect(state.api).toHaveBeenCalledWith(
      "/store-api/account/agent-links/purchases/p1",
      { approve: true },
    ),
  );
  await user.click(screen.getByRole("button", { name: "Decline" }));
  expect(
    await screen.findByText("That did not work. Please try again."),
  ).toBeTruthy();
});

it("answers a consent request with the granted scopes and purchase limits", async () => {
  const user = userEvent.setup();
  history.replaceState(null, "", "/account?agent_link=req-1");
  state.api.mockImplementation(async (path: string, body?: any) => {
    if (path === "/store-api/account/agent-links")
      return { links: [], purchases: [] };
    if (path === "/store-api/account/agent-links/requests/req-1" && !body)
      return {
        id: "req-1",
        agentId: "anon",
        agentName: "Deal finder",
        agentBound: false,
        requestedScopes: ["catalog", "purchase"],
      };
    return { redirectUrl: "https://agent.example.test/callback?code=x" };
  });
  view();
  expect(
    await screen.findByText("Deal finder wants to shop for you"),
  ).toBeTruthy();
  expect(screen.getByRole("note")).toBeTruthy();
  expect(screen.getByText("No agent is linked to your account.")).toBeTruthy();

  await user.click(
    screen.getByRole("checkbox", {
      name: "Search products and see your prices",
    }),
  );
  await user.type(screen.getByLabelText("Limit per order (EUR)"), "50");
  await user.click(screen.getByRole("button", { name: "Allow" }));
  await waitFor(() =>
    expect(state.api).toHaveBeenCalledWith(
      "/store-api/account/agent-links/requests/req-1",
      {
        approve: true,
        scopes: ["purchase"],
        controls: expect.objectContaining({ orderLimitMinor: 5000 }),
      },
    ),
  );

  await user.click(
    screen.getByRole("checkbox", {
      name: "Buy with your saved details, within your limits",
    }),
  );
  expect(screen.getByText("Allow at least one permission.")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Deny" }));
  await waitFor(() =>
    expect(state.api).toHaveBeenCalledWith(
      "/store-api/account/agent-links/requests/req-1",
      expect.objectContaining({ approve: false, scopes: [] }),
    ),
  );
});

it("says when a consent request is gone and when the links cannot be read", async () => {
  history.replaceState(null, "", "/account?agent_link=expired");
  state.api.mockRejectedValue(new Error("gone"));
  view();
  expect(
    await screen.findByText(/This request has expired or was already answered/),
  ).toBeTruthy();
  expect(
    await screen.findByText("That did not work. Please try again."),
  ).toBeTruthy();
});
