/** Studio agent payments: rules per agent, recognised keys, waiting approvals and payment evidence; read-only users see everything without actions. */
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { StudioContext } from "../../src/admin/shell/StudioContext";
import type { StudioController } from "../../src/admin/shell/useStudioController";
import { LocaleScope } from "../../src/shared/i18n/i18n";
import AgentPaymentsRoute from "../../../components/payments/ui/admin/payments/AgentPaymentsRoute";

const overview = {
  policies: [
    {
      agent: "*",
      allowed: true,
      maxOrderMinor: 50000,
      maxDayMinor: null,
      mandateRequired: false,
      approvalThresholdMinor: 20000,
      blockedCategories: ["alcohol"],
      revision: 1,
    },
    {
      agent: "visa_tap:k1",
      allowed: false,
      maxOrderMinor: null,
      maxDayMinor: 100000,
      mandateRequired: true,
      approvalThresholdMinor: null,
      blockedCategories: [],
      revision: 4,
    },
  ],
  agents: [
    {
      scheme: "visa_tap",
      keyId: "k1",
      name: "Card agent",
      jwk: { kty: "OKP" },
      active: true,
      revision: 2,
    },
    {
      scheme: "web_bot_auth",
      keyId: "bot",
      name: "Crawler agent",
      jwk: { kty: "EC" },
      active: false,
      revision: 1,
    },
    {
      scheme: "ap2_platform",
      keyId: "issuer",
      name: "Mandate issuer",
      jwk: {},
      active: true,
      revision: 1,
    },
  ],
  approvals: [
    {
      id: "a1",
      agent: "visa_tap:k1",
      amountMinor: 25000,
      currency: "EUR",
      state: "pending",
      requestedAt: 1764500000,
    },
    {
      id: "a2",
      agent: "*",
      amountMinor: 100,
      currency: "EUR",
      state: "approved",
      requestedAt: 1764400000,
    },
  ],
  payments: [
    {
      id: "p1",
      orderId: "o1",
      agent: "unverified",
      identity: null,
      protocol: "acp",
      amountMinor: 1999,
      currency: "EUR",
      credentialKind: null,
      tokenDigest: "sha256:abc",
      constraints: { max: 2000 },
      mandates: null,
      state: "refused",
      refusal: "over_limit",
      providerRef: null,
      paymentState: null,
      createdAt: 1764500000,
    },
    {
      id: "p2",
      orderId: "o2",
      agent: "visa_tap:k1",
      identity: { verified: true },
      protocol: "ap2",
      amountMinor: 4500,
      currency: "EUR",
      credentialKind: "network_token",
      tokenDigest: null,
      constraints: null,
      mandates: { intent: "signed" },
      state: "consumed",
      refusal: null,
      providerRef: "pi_1",
      paymentState: "captured",
      createdAt: 1764500000,
    },
    {
      id: "p3",
      orderId: "o3",
      agent: "web_bot_auth:bot",
      identity: { verified: false },
      protocol: "ucp",
      amountMinor: 500,
      currency: "EUR",
      credentialKind: "vault",
      tokenDigest: null,
      constraints: null,
      mandates: null,
      state: "mystery",
      refusal: null,
      providerRef: null,
      paymentState: null,
      createdAt: 1764500000,
    },
  ],
  credentialMethods: [
    {
      provider: "stripe",
      method: "card",
      credentialKinds: ["network_token", "spt"],
    },
  ],
};

function view(request: (...args: any[]) => Promise<any>, access: string[]) {
  const context = { request, access } as unknown as StudioController;
  return render(
    <LocaleScope locale="en-GB">
      <StudioContext.Provider value={context}>
        <AgentPaymentsRoute />
      </StudioContext.Provider>
    </LocaleScope>,
  );
}

it("edits rules, decides approvals and registers, toggles and rejects agent keys", async () => {
  const user = userEvent.setup();
  const request = vi.fn(async (path: string, body?: any, _method?: string) => {
    if (path === "/api/agent-payments") return overview;
    if (path === "/api/agent-payments/approvals/a1" && !body.approve)
      throw new Error("already decided");
    return {};
  });
  view(request, ["payments.read", "payments.manage"]);
  expect(await screen.findByText("stripe · card")).toBeTruthy();
  expect(screen.getByText("Charged")).toBeTruthy();
  expect(screen.getByText("over_limit")).toBeTruthy();
  expect(screen.getByText("Placed")).toBeTruthy();
  expect(screen.getAllByText("Crawler agent").length).toBeGreaterThan(0);

  const order = screen.getByLabelText("Maximum per order (minor units)");
  await waitFor(() => expect((order as HTMLInputElement).value).toBe("50000"));
  await user.clear(order);
  await user.type(order, "60000");
  await user.type(screen.getByLabelText("Maximum per day (minor units)"), "x");
  await user.click(
    screen.getByRole("checkbox", { name: /Require a signed AP2 mandate/ }),
  );
  await user.click(screen.getByRole("checkbox", { name: "Accept purchases" }));
  await user.type(
    screen.getByLabelText("Blocked category IDs (comma separated)"),
    ", tobacco ,",
  );
  await user.click(screen.getByRole("button", { name: "Save rule" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/agent-payments/policies/*",
      {
        revision: 1,
        allowed: false,
        maxOrderMinor: 60000,
        maxDayMinor: null,
        mandateRequired: true,
        approvalThresholdMinor: 20000,
        blockedCategories: ["alcohol", "tobacco"],
      },
      "PUT",
    ),
  );
  expect(screen.queryByRole("button", { name: "Remove" })).toBeNull();

  await user.selectOptions(screen.getByLabelText("Applies to"), "visa_tap:k1");
  expect(
    (screen.getByLabelText("Maximum per day (minor units)") as HTMLInputElement)
      .value,
  ).toBe("100000");
  await user.click(screen.getByRole("button", { name: "Remove" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/agent-payments/policies/visa_tap%3Ak1",
      { revision: 4 },
      "DELETE",
    ),
  );
  await user.selectOptions(screen.getByLabelText("Applies to"), "unverified");
  expect(
    (
      screen.getByLabelText(
        "Maximum per order (minor units)",
      ) as HTMLInputElement
    ).value,
  ).toBe("");

  await user.click(screen.getByRole("button", { name: "Approve" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith("/api/agent-payments/approvals/a1", {
      approve: true,
    }),
  );
  expect(await screen.findByText("Saved.")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Deny" }));
  expect(await screen.findByText("already decided")).toBeTruthy();

  await user.click(screen.getAllByRole("button", { name: "Deactivate" })[0]);
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/agent-payments/agents",
      {
        scheme: "visa_tap",
        keyId: "k1",
        name: "Card agent",
        jwk: { kty: "OKP" },
        active: false,
        revision: 2,
      },
      "PUT",
    ),
  );
  await user.click(screen.getByRole("button", { name: "Activate" }));

  await user.selectOptions(screen.getByLabelText("Scheme"), "web_bot_auth");
  await user.type(screen.getByLabelText("Key ID"), " new-key ");
  await user.type(screen.getByLabelText("Name"), "New agent");
  const jwk = screen.getByLabelText("Public key (JWK)");
  await user.type(jwk, "not json");
  await user.click(screen.getByRole("button", { name: "Register key" }));
  expect(
    await screen.findByText("The public key is not valid JSON."),
  ).toBeTruthy();
  await user.clear(jwk);
  await user.click(jwk);
  await user.paste('{"kty":"OKP","x":"abc"}');
  await user.click(screen.getByRole("button", { name: "Register key" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/agent-payments/agents",
      {
        scheme: "web_bot_auth",
        keyId: "new-key",
        name: "New agent",
        jwk: { kty: "OKP", x: "abc" },
        active: true,
        revision: 0,
      },
      "PUT",
    ),
  );
  const evidence = screen.getAllByText("Evidence", { selector: "summary" })[1];
  await user.click(evidence);
  expect(
    within(evidence.parentElement!).getByText(/"providerRef": "pi_1"/),
  ).toBeTruthy();
});

it("shows empty sections read-only", async () => {
  view(
    vi.fn(async () => ({
      policies: [],
      agents: [],
      approvals: [],
      payments: [],
      credentialMethods: [],
    })),
    ["payments.read"],
  );
  expect(await screen.findByText("No agent has paid yet.")).toBeTruthy();
  expect(screen.getByText(/No connected payment method/)).toBeTruthy();
  expect(screen.getByText("No purchase is waiting for approval.")).toBeTruthy();
  expect(screen.getByText("No agent keys registered.")).toBeTruthy();
  expect(screen.getByText(/You can view agent payments/)).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Save rule" })).toBeNull();
});

it("shows a load error instead of the spinner", async () => {
  view(
    vi.fn(async () => {
      throw new Error("gateway down");
    }),
    ["payments.read"],
  );
  expect(await screen.findByText("gateway down")).toBeTruthy();
});
