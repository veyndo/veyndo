/** Unit tests for @veyndo/headless bridge, ControlledWorkspaceRenderer, and TrustedHostShell sandbox boundary. */
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import {
  ControlledWorkspaceRenderer,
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
});
