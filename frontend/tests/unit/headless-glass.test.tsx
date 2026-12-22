/** Unit tests for @veyndo/headless bridge, ControlledWorkspaceRenderer, and TrustedHostShell sandbox boundary. */
import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import {
  ControlledWorkspaceRenderer,
  derivePatternsFromTasks,
  PATTERN_IDS,
  PatternSurfaceRenderer,
  TrustedHostShell,
} from "../../src/shared/glass";
import { createHeadlessEisBridge, formatMinorUnits } from "../../src/kit/api";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import { responseError } from "../../src/shared/i18n/errors-i18n";

describe("headless Glass SDK & Controlled/Trusted Ring-3 components", () => {
  it("formats minor units cleanly without client price math", () => {
    expect(formatMinorUnits(4299, "EUR", "en-US")).toContain("42.99");
    expect(formatMinorUnits(5, "slot", "en-US")).toBe("5 slot");
  });

  it("drives ControlledWorkspaceRenderer from ActionSpace without AI session", async () => {
    const request = vi.fn(async (path: string) => {
      if (path.startsWith("/api/merchant/commerce/eis/action-space")) {
        return {
          tenant: "demo",
          principalId: "@self",
          projectLockDigest: "lock-1",
          actions: [
            {
              actionId: "inspect_project_lock",
              verb: "inspect_project_lock",
              title: "Inspect ProjectLock",
              description: "Inspect locked capabilities",
              mcpToolName: "eis.inspect_project_lock",
              inputSchema: {},
              riskLevel: "read",
              requiresConfirmation: false,
              requiresMandateApproval: false,
              permitted: true,
              executable: true,
              defaults: {},
              expectedReceiptFields: ["operation"],
            },
          ],
          blockedActions: [],
          evaluators: [],
          mcpTools: [],
        };
      }
      if (path === "/api/merchant/commerce/eis/execute") {
        return {
          operation: "inspect_project_lock",
          revision: 1,
          tenant: "demo",
          actor: "@self",
          idempotencyKey: "hl-1",
          affectedIds: [],
          events: ["kernel.project_lock.inspected"],
          nextActions: [],
          result: { lockDigest: "lock-1" },
        };
      }
      return {};
    });

    render(
      <LocaleProvider>
        <ControlledWorkspaceRenderer request={request} />
      </LocaleProvider>,
    );

    await waitFor(() =>
      expect(screen.getByText("Inspect ProjectLock")).toBeTruthy(),
    );
    fireEvent.click(
      screen.getByRole("button", { name: /Execute Verb|Verb ausführen/i }),
    );
    await waitFor(() =>
      expect(screen.getByTestId("controlled-receipt").textContent).toContain(
        "lock-1",
      ),
    );
  });

  it("mounts TrustedHostShell iframe with opaque sandbox without allow-same-origin", async () => {
    const request = vi.fn(async (path: string) => {
      if (path.includes("/glass/active")) {
        return {
          active: true,
          activeDigest: "art-123",
          html: "<!doctype html><html><body><p>Preview</p></body></html>",
        };
      }
      return {};
    });

    render(
      <LocaleProvider>
        <TrustedHostShell request={request} tenant="demo" mode="storefront" />
      </LocaleProvider>,
    );

    const frame = await screen.findByTestId("isolated-glass-iframe");
    expect(frame.getAttribute("sandbox")).toBe("allow-scripts allow-forms");
    expect(frame.getAttribute("sandbox")).not.toContain("allow-same-origin");

    const bridge = createHeadlessEisBridge(request);
    const space = await bridge.inspectActionSpace({ agreementId: "agr-1" });
    expect(space).toBeDefined();
  });

  it("queues veyndo.studio.propose safely without auto-applying and ignores untrusted sources", async () => {
    const request = vi.fn(async (path: string) => {
      if (path.includes("/glass/active")) {
        return {
          active: true,
          activeDigest: "art-studio-1",
          html: "<!doctype html><html><body><p>Studio</p></body></html>",
        };
      }
      return {};
    });
    const onStudioProposal = vi.fn();

    render(
      <LocaleProvider>
        <TrustedHostShell
          request={request}
          tenant="demo"
          mode="merchant"
          onStudioProposal={onStudioProposal}
        />
      </LocaleProvider>,
    );

    const frame = (await screen.findByTestId(
      "isolated-glass-iframe",
    )) as HTMLIFrameElement;

    window.dispatchEvent(
      new MessageEvent("message", {
        source: window,
        data: {
          type: "veyndo.studio.propose",
          region: "headline",
          instruction: "Should be ignored",
        },
      }),
    );
    expect(screen.queryByTestId("studio-proposal-banner")).toBeNull();

    window.dispatchEvent(
      new MessageEvent("message", {
        source: frame.contentWindow,
        data: {
          type: "veyndo.studio.propose",
          region: "  headline  ",
          instruction: "  Tighten hero cards  ",
        },
      }),
    );

    const banner = await screen.findByTestId("studio-proposal-banner");
    expect(banner.textContent).toContain("Tighten hero cards");
    expect(banner.textContent).toContain("headline");
    expect(onStudioProposal).not.toHaveBeenCalled();
    expect(
      request.mock.calls.some(([path]) => String(path).includes("/promote")),
    ).toBe(false);

    fireEvent.click(screen.getByTestId("studio-proposal-send-btn"));
    expect(onStudioProposal).toHaveBeenCalledWith(
      expect.objectContaining({
        region: "headline",
        instruction: "Tighten hero cards",
        activeDigest: "art-studio-1",
      }),
    );
    expect(screen.queryByTestId("studio-proposal-banner")).toBeNull();
  });

  it("renders structured inputs from action defaults inside ControlledWorkspaceRenderer", async () => {
    const request = vi.fn(async (path: string) => {
      if (path.startsWith("/api/merchant/commerce/eis/action-space")) {
        return {
          tenant: "demo",
          principalId: "@self",
          projectLockDigest: "lock-2",
          actions: [
            {
              actionId: "quote_slot",
              verb: "request_quote",
              title: "Request Quote",
              description: "Price a window",
              mcpToolName: "eis.request_quote",
              inputSchema: {},
              riskLevel: "write",
              requiresConfirmation: false,
              requiresMandateApproval: false,
              permitted: true,
              executable: true,
              defaults: { quantity: 2, acceptTerms: true },
              expectedReceiptFields: ["operation"],
            },
          ],
          blockedActions: [],
          evaluators: [],
          mcpTools: [],
        };
      }
      if (path === "/api/merchant/commerce/eis/execute") {
        return {
          operation: "request_quote",
          revision: 1,
          tenant: "demo",
          actor: "@self",
          idempotencyKey: "hl-2",
          affectedIds: [],
          events: [],
          nextActions: [],
          result: { totalMinor: 2500 },
        };
      }
      return {};
    });

    render(
      <LocaleProvider>
        <ControlledWorkspaceRenderer request={request} />
      </LocaleProvider>,
    );

    const qtyInput = (await screen.findByLabelText(
      "Quantity",
    )) as HTMLInputElement;
    fireEvent.change(qtyInput, { target: { value: "5" } });
    fireEvent.click(
      screen.getByRole("button", { name: /Execute Verb|Verb ausführen/i }),
    );
    await waitFor(() =>
      expect(request).toHaveBeenCalledWith(
        "/api/merchant/commerce/eis/execute",
        expect.objectContaining({
          verb: "request_quote",
          args: { quantity: 5, acceptTerms: true },
        }),
        "POST",
      ),
    );
  });

  it("shows a refused action in the mandate queue, names its approval on the next run and lets another person approve it", async () => {
    const approval = {
      mandateId: "m-buyer",
      holderPrincipalId: "agent",
      verb: "commit_agreement",
      subject: "quote:q-1",
      amountMinor: 4_000_000,
      unit: "EUR",
      approvalDigest: "digest-1",
      state: "requested",
      expiresAtEpochSecs: 1_797_937_275,
    };
    const entry = (
      verb: string,
      actionId: string,
      defaults: Record<string, unknown>,
    ) => ({
      actionId,
      verb,
      title: verb,
      description: verb,
      mcpToolName: `eis.${verb}`,
      inputSchema: {},
      riskLevel: "financial",
      requiresConfirmation: true,
      requiresMandateApproval: true,
      permitted: true,
      executable: true,
      defaults,
      expectedReceiptFields: [],
    });
    let approvals: unknown[] = [];
    let actions = [
      entry("commit_agreement", "commit_agreement", { quoteId: "q-1" }),
    ];
    const request = vi.fn(
      async (path: string, body?: unknown): Promise<unknown> => {
        if (path.startsWith("/api/merchant/commerce/eis/action-space"))
          return {
            tenant: "demo",
            principalId: "agent",
            projectLockDigest: "lock-3",
            actions,
            blockedActions: [],
            approvals,
            evaluators: [],
            mcpTools: [],
          };
        if ((body as { verb: string }).verb === "commit_agreement") {
          approvals = [{ ...approval, canApprove: false }];
          throw responseError("Above the threshold", 403, {
            kind: "permission_denied",
            approval,
          });
        }
        return { operation: "approve_mandate_action", events: [], result: {} };
      },
    );
    const sent = (verb: string) =>
      request.mock.calls
        .map(([, body]) => body as { verb?: string; args?: unknown })
        .filter((body) => body?.verb === verb)
        .map((body) => body.args);
    const view = () => (
      <LocaleProvider>
        <ControlledWorkspaceRenderer request={request} />
      </LocaleProvider>
    );

    const holder = render(view());
    const run = { name: /Execute Verb|Verb ausführen/i };
    fireEvent.click(await screen.findByRole("button", run));
    const queue = await screen.findByTestId("mandate-queue");
    expect(queue.textContent).toContain("40,000.00");
    expect(queue.textContent).toContain("quote:q-1");
    expect(within(queue).queryByRole("button")).toBeNull();
    await screen.findByText(/Run it again unchanged once it is approved/);
    fireEvent.click(screen.getByRole("button", run));
    await waitFor(() =>
      expect(sent("commit_agreement")).toEqual([
        { quoteId: "q-1" },
        { quoteId: "q-1", approvalDigest: "digest-1" },
      ]),
    );
    holder.unmount();

    approvals = [{ ...approval, canApprove: true }];
    actions = [
      entry("approve_mandate_action", "approve_mandate_action:digest-1", {
        mandateId: "m-buyer",
        approvalDigest: "digest-1",
      }),
    ];
    render(view());
    fireEvent.click(
      within(await screen.findByTestId("mandate-queue")).getByRole("button"),
    );
    await waitFor(() =>
      expect(sent("approve_mandate_action")).toEqual([
        { mandateId: "m-buyer", approvalDigest: "digest-1" },
      ]),
    );
  });

  it("renders all 36 domain-agnostic UI patterns without business-model branches", () => {
    expect(PATTERN_IDS).toHaveLength(36);
    const onExecute = vi.fn();
    render(
      <LocaleProvider>
        <PatternSurfaceRenderer
          patterns={PATTERN_IDS}
          actions={[
            {
              actionId: "hold_slot",
              verb: "reserve_allocation",
              title: "Reserve slot",
              description: "Hold capacity window",
              mcpToolName: "eis.reserve_allocation",
              inputSchema: {},
              riskLevel: "write",
              requiresConfirmation: false,
              requiresMandateApproval: false,
              permitted: true,
              executable: true,
              defaults: {},
              expectedReceiptFields: [],
            },
          ]}
          events={["allocation.held"]}
          onExecute={onExecute}
        />
      </LocaleProvider>,
    );

    expect(screen.getByTestId("pattern-surface-renderer")).toBeTruthy();
    expect(document.querySelectorAll("[data-pattern-id]").length).toBe(36);
    expect(screen.getAllByText("allocation.held")).toHaveLength(3);
    fireEvent.click(screen.getByRole("button", { name: "+" }));
    expect(screen.getAllByText(/Quantity: 2|Menge: 2/).length).toBeGreaterThan(
      0,
    );
    const submitBtn = screen.getByRole("button", {
      name: /Confirm & execute|Bestätigen & ausführen/i,
    }) as HTMLButtonElement;
    expect(submitBtn.disabled).toBe(true);
    fireEvent.click(
      screen.getByLabelText(/I confirm the terms|Ich bestätige Bedingungen/i),
    );
    expect(submitBtn.disabled).toBe(false);
    fireEvent.click(submitBtn);
    expect(onExecute).toHaveBeenCalledWith(
      expect.objectContaining({ actionId: "hold_slot" }),
      { quantity: 2, consentConfirmed: true },
    );
    expect(
      derivePatternsFromTasks([
        { pattern: "allocation" },
        { pattern: "valuation" },
      ]),
    ).toEqual([
      "availability_calendar",
      "time_slot_picker",
      "quantity_stepper",
      "price_breakdown",
      "tariff_comparison",
      "quote_review",
    ]);
  });
});
