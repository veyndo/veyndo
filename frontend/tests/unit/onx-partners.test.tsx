/** onX partner panel: capture needs a marketplace channel and language, the key shows once, revocation needs confirmation and the event log redelivers. */
import { QueryProvider } from "../../src/kit/query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { it, expect, vi } from "vitest";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import OnxPartners from "../../../components/apps/ui/admin/developer/OnxPartners";

const channels = [
  {
    id: "market",
    revision: 1,
    data: {
      name: { "en-GB": "Market" },
      kind: "marketplace",
      active: true,
      locales: ["de-DE", "en-GB"],
    },
  },
  {
    id: "default",
    revision: 1,
    data: {
      name: { "en-GB": "Shop" },
      kind: "storefront",
      active: true,
      locales: ["en-GB"],
    },
  },
];

function setup(permissions = ["team.manage", "settings.read"]) {
  let partners: any[] = [];
  const request = vi.fn(async (path: string, body?: any, method?: string) => {
    if (path === "/api/auth/access") return { permissions };
    if (path === "/api/automation") return { channels };
    if (path === "/api/onx/partners" && method === "POST") {
      partners = [
        {
          id: "p1",
          name: body.name,
          capabilities: body.capabilities,
          events: body.events,
          salesChannelId: body.salesChannelId ?? null,
          locale: body.locale ?? null,
          active: true,
          revision: 1,
          pendingEvents: 0,
          createdAt: "2026-12-01T10:00:00Z",
        },
      ];
      return {
        partner: partners[0],
        key: "rac_synthetic",
        workspace: "shop",
        endpoint: "/onx/mcp",
      };
    }
    if (path === "/api/onx/partners")
      return {
        partners,
        eventTypes: ["order.created", "fulfillment.shipped"],
        capabilities: ["read", "fulfill", "capture"],
      };
    if (path === "/api/onx/partners/p1/events")
      return {
        events: [
          {
            eventId: "7",
            type: "order.created",
            orderId: "o1",
            state: "acknowledged",
            attempts: 2,
            occurredAt: "2026-12-01T10:00:00Z",
          },
        ],
        next: null,
      };
    if (method === "DELETE") {
      partners = partners.map((p) => ({ ...p, active: false, revision: 2 }));
      return { revoked: true };
    }
    return {};
  });
  render(
    <QueryProvider scope="shop-test">
      <LocaleProvider>
        <OnxPartners request={request} />
      </LocaleProvider>
    </QueryProvider>,
  );
  return request;
}

it("connects a capturing partner only with a marketplace channel and language, and shows its key once", async () => {
  const user = userEvent.setup();
  const request = setup();
  await screen.findByRole("button", { name: "Connect partner" });
  await user.type(screen.getByLabelText("Partner name"), "Synthetic OMS");
  await user.click(await screen.findByLabelText(/Capture paid orders/));
  expect(
    screen.getByRole("button", { name: "Connect partner" }),
  ).toBeDisabled();
  const channel = screen.getByLabelText(/Marketplace sales channel/);
  expect(within(channel).queryByText("Shop")).not.toBeInTheDocument();
  await user.selectOptions(channel, "market");
  await user.selectOptions(screen.getByLabelText("Order language"), "de-DE");
  await user.click(screen.getByLabelText("order.created"));
  await user.click(screen.getByRole("button", { name: "Connect partner" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/onx/partners",
      {
        name: "Synthetic OMS",
        capabilities: ["read", "capture"],
        events: ["order.created"],
        expiresInDays: 90,
        salesChannelId: "market",
        locale: "de-DE",
      },
      "POST",
    ),
  );
  expect(await screen.findByText("rac_synthetic")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Hide key" }));
  expect(screen.queryByText("rac_synthetic")).not.toBeInTheDocument();
});

it("opens the event log, redelivers an event and revokes only after confirmation", async () => {
  const user = userEvent.setup();
  const request = setup();
  await user.type(await screen.findByLabelText("Partner name"), "ERP");
  await user.click(screen.getByRole("button", { name: "Connect partner" }));
  await user.click(await screen.findByRole("button", { name: "Event log" }));
  expect(await screen.findByText("Confirmed")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Deliver again" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/onx/partners/p1/events/7/redeliver",
      {},
      "POST",
    ),
  );
  await user.click(screen.getByRole("button", { name: "Revoke key" }));
  expect(request.mock.calls.some((c) => c[2] === "DELETE")).toBe(false);
  await user.click(
    screen.getAllByRole("button", { name: "Revoke key" }).at(-1)!,
  );
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/onx/partners/p1",
      undefined,
      "DELETE",
    ),
  );
});

it("shows nothing and reads no partners without team management", async () => {
  const request = setup(["orders.read"]);
  await waitFor(() => expect(request).toHaveBeenCalledWith("/api/auth/access"));
  expect(screen.queryByText("onX partners")).not.toBeInTheDocument();
  expect(request.mock.calls.some((c) => c[0] === "/api/onx/partners")).toBe(
    false,
  );
});
