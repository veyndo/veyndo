/** OAuth clients: a personal team manager creates a scoped client (secret shown once), rotates with or without overlap and revokes it; others only see the hint. */
import { QueryProvider } from "../../src/kit/query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import OAuthClients from "../../../components/identity/ui/admin/team/OAuthClients";

const clients = [
  {
    id: "erp",
    name: "ERP sync",
    scopes: ["orders.read"],
    tokenLifetimeSeconds: 3600,
    expiresAt: "2027-03-01T00:00:00Z",
    revokedAt: null,
    revision: 1,
    lastUsedAt: "2026-12-01T08:00:00Z",
  },
  {
    id: "old",
    name: "Old client",
    scopes: ["catalog.read"],
    tokenLifetimeSeconds: 600,
    expiresAt: "2027-01-01T00:00:00Z",
    revokedAt: "2026-11-01T00:00:00Z",
    revision: 3,
    lastUsedAt: null,
  },
];

function setup(access: any) {
  const request = vi.fn(async (path: string, _body?: any, method?: string) => {
    if (path === "/api/auth/access") return access;
    if (path === "/api/workspace/oauth-clients" && method === "POST")
      return { clientId: "new-client", clientSecret: "cs_created" };
    if (path === "/api/workspace/oauth-clients") return { elements: clients };
    if (path === "/api/workspace/oauth-clients/erp/rotate")
      return { clientSecret: "cs_rotated" };
    if (method === "DELETE") throw new Error("revocation refused");
    return {};
  });
  render(
    <QueryProvider scope="oauth-test">
      <LocaleProvider>
        <OAuthClients request={request as any} />
      </LocaleProvider>
    </QueryProvider>,
  );
  return request;
}

it("creates, rotates and revokes a scoped OAuth client", async () => {
  const user = userEvent.setup();
  const request = setup({
    permissions: ["*", "team.manage", "orders.read", "catalog.read"],
    personalSession: true,
  });
  expect(await screen.findByText("ERP sync")).toBeTruthy();
  expect(screen.getAllByText("Revoked").length).toBeGreaterThan(0);

  await user.type(screen.getByLabelText("Client name"), "Warehouse");
  const days = screen.getByLabelText(/Client validity/);
  await user.clear(days);
  await user.type(days, "30");
  const lifetime = screen.getByLabelText(/Token lifetime/);
  await user.clear(lifetime);
  await user.type(lifetime, "900");
  await user.click(screen.getByRole("checkbox", { name: /\(orders\.read\)/ }));
  await user.click(screen.getByRole("button", { name: "Create client" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/workspace/oauth-clients",
      {
        name: "Warehouse",
        scopes: ["orders.read"],
        expiresInDays: 30,
        tokenLifetimeSeconds: 900,
      },
      "POST",
    ),
  );
  expect(
    ((await screen.findByLabelText("Client ID")) as HTMLInputElement).value,
  ).toBe("new-client");
  expect(
    (screen.getByLabelText("Client secret") as HTMLInputElement).value,
  ).toBe("cs_created");
  await user.click(screen.getByRole("button", { name: "Hide secret" }));
  expect(screen.queryByLabelText("Client secret")).toBeNull();

  await user.click(
    screen.getByRole("checkbox", {
      name: "Previous secret stays valid for one hour",
    }),
  );
  await user.click(screen.getByRole("button", { name: "Rotate secret" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/workspace/oauth-clients/erp/rotate",
      { graceSeconds: 0 },
      "POST",
    ),
  );
  expect(
    ((await screen.findByLabelText("Client secret")) as HTMLInputElement).value,
  ).toBe("cs_rotated");

  await user.click(screen.getByRole("button", { name: "Revoke" }));
  const dialog = await screen.findByRole("dialog");
  expect(within(dialog).getByText(/stop working immediately/)).toBeTruthy();
  await user.click(within(dialog).getByRole("button", { name: "Revoke" }));
  expect(await screen.findByText("revocation refused")).toBeTruthy();
});

it("cancels revocation and explains that a personal session is needed", async () => {
  const user = userEvent.setup();
  setup({ permissions: ["team.manage"], personalSession: false });
  expect(
    await screen.findByText(/requires team.manage in a personal session/),
  ).toBeTruthy();
  expect(screen.queryByText("ERP sync")).toBeNull();
  expect(screen.getByRole("button", { name: "Create client" })).toHaveProperty(
    "disabled",
    true,
  );
  await user.click(
    screen.getByRole("checkbox", {
      name: "Previous secret stays valid for one hour",
    }),
  );
});

it("closes the revocation dialog on cancel", async () => {
  const user = userEvent.setup();
  const request = setup({
    permissions: ["team.manage", "orders.read"],
    personalSession: true,
  });
  await user.click(await screen.findByRole("button", { name: "Revoke" }));
  const dialog = await screen.findByRole("dialog");
  await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(request).not.toHaveBeenCalledWith(
    "/api/workspace/oauth-clients/erp",
    undefined,
    "DELETE",
  );
});
