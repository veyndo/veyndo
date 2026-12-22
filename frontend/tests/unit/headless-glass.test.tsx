/** Unit tests for @veyndo/headless bridge, ControlledWorkspaceRenderer, and TrustedHostShell sandbox boundary. */
import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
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

const studioProposal = {
  type: "veyndo.studio.propose",
  region: "  headline  ",
  instruction: "  Tighten hero cards  ",
};

function activeDesign(digest: string) {
  return {
    active: true,
    activeDigest: digest,
    html: `<!doctype html><html><body><p>${digest}</p></body></html>`,
  };
}

/** Deliver one window message and let every state update it causes settle before the assertion. */
async function deliver(
  source: MessageEventSource | null,
  data: unknown = studioProposal,
) {
  await act(async () => {
    window.dispatchEvent(new MessageEvent("message", { source, data }));
  });
}

function renderStudioShell(request: (path: string) => Promise<unknown>) {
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
  return onStudioProposal;
}

async function studioFrame() {
  return (await screen.findByTestId(
    "isolated-glass-iframe",
  )) as HTMLIFrameElement;
}

// CI repeats the boundary tests in one process, in random order, so a result that depends on
// timing or on an earlier test shows up there instead of as an occasional red run.
const repeats = Number(process.env.HANDOFF_REPEATS ?? 0);

describe(
  "Studio proposals crossing the trusted host boundary",
  { repeats },
  () => {
    it("shows no banner and calls nothing for messages the isolated frame did not send", async () => {
      const request = vi.fn(async () => activeDesign("art-studio-1"));
      const onStudioProposal = renderStudioShell(request);
      const frame = await studioFrame();
      const foreignFrame = document.body.appendChild(
        document.createElement("iframe"),
      );
      try {
        expect(foreignFrame.contentWindow).not.toBe(frame.contentWindow);
        const callsBefore = request.mock.calls.length;
        for (const source of [window, foreignFrame.contentWindow, null]) {
          await deliver(source);
          await deliver(source, {
            type: "veyndo.headless.exec",
            requestId: "foreign-1",
            verb: "commit_agreement",
          });
          expect(screen.queryByTestId("studio-proposal-banner")).toBeNull();
          expect(screen.queryByTestId("trusted-reloaded-receipt")).toBeNull();
        }
        expect(onStudioProposal).not.toHaveBeenCalled();
        expect(request.mock.calls).toHaveLength(callsBefore);
      } finally {
        foreignFrame.remove();
      }
    });

    it("queues a proposal of the isolated frame until the host sends it", async () => {
      const request = vi.fn(async (_path: string) =>
        activeDesign("art-studio-1"),
      );
      const onStudioProposal = renderStudioShell(request);
      const frame = await studioFrame();
      await deliver(frame.contentWindow);

      const banner = screen.getByTestId("studio-proposal-banner");
      expect(banner.textContent).toContain("Tighten hero cards");
      expect(banner.textContent).toContain("headline");
      expect(onStudioProposal).not.toHaveBeenCalled();
      expect(
        request.mock.calls.some(([path]) => path.includes("/promote")),
      ).toBe(false);

      fireEvent.click(screen.getByTestId("studio-proposal-send-btn"));
      expect(onStudioProposal).toHaveBeenCalledTimes(1);
      expect(onStudioProposal).toHaveBeenCalledWith(
        expect.objectContaining({
          region: "headline",
          instruction: "Tighten hero cards",
          activeDigest: "art-studio-1",
        }),
      );
      expect(screen.queryByTestId("studio-proposal-banner")).toBeNull();
    });

    it("accepts nothing before a late active design arrives and then names that design", async () => {
      let answer: (design: unknown) => void = () => {};
      const late = new Promise<unknown>((resolve) => {
        answer = resolve;
      });
      const onStudioProposal = renderStudioShell(vi.fn(() => late));
      // No frame exists yet, so no window can be the trusted sender.
      expect(screen.queryByTestId("isolated-glass-iframe")).toBeNull();
      for (const source of [window, null]) await deliver(source);
      expect(screen.queryByTestId("studio-proposal-banner")).toBeNull();

      await act(async () => answer(activeDesign("art-late")));
      const frame = await studioFrame();
      expect(screen.queryByTestId("studio-proposal-banner")).toBeNull();
      await deliver(frame.contentWindow);
      fireEvent.click(screen.getByTestId("studio-proposal-send-btn"));
      expect(onStudioProposal).toHaveBeenCalledTimes(1);
      expect(onStudioProposal).toHaveBeenCalledWith(
        expect.objectContaining({ activeDigest: "art-late" }),
      );
    });

    it("hands over the digest a proposal was made for when another design becomes active before the click", async () => {
      let digest = "art-proposed";
      const request = vi.fn(async (path: string) => {
        if (path.endsWith("/glass/rollback")) digest = "art-restored";
        return path.includes("/glass/active") ? activeDesign(digest) : {};
      });
      const onStudioProposal = renderStudioShell(request);
      const frame = await studioFrame();
      await deliver(frame.contentWindow);

      fireEvent.click(screen.getByTestId("trusted-rollback-btn"));
      await screen.findByText("art-restored");
      // The queued edit still describes the replaced design; relabelling it would hide that it is stale.
      fireEvent.click(screen.getByTestId("studio-proposal-send-btn"));
      expect(onStudioProposal).toHaveBeenLastCalledWith(
        expect.objectContaining({ activeDigest: "art-proposed" }),
      );

      await deliver((await studioFrame()).contentWindow);
      fireEvent.click(screen.getByTestId("studio-proposal-send-btn"));
      expect(onStudioProposal).toHaveBeenCalledTimes(2);
      expect(onStudioProposal).toHaveBeenLastCalledWith(
        expect.objectContaining({ activeDigest: "art-restored" }),
      );
    });
  },
);
