/** Unit tests for @veyndo/headless bridge, ControlledWorkspaceRenderer, and TrustedHostShell sandbox boundary. */
import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import {
  ControlledWorkspaceRenderer,
  TrustedHostShell,
} from "../../src/shared/glass";
import { createHeadlessEisBridge, formatMinorUnits } from "../../src/kit/api";
import { formatMinorUnits as sdkFormatMinorUnits } from "../../../sdks/headless/src/money";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import { responseError } from "../../src/shared/i18n/errors-i18n";
import { glassError } from "../../src/shared/i18n/glass-errors-i18n";

describe("headless Glass SDK & Controlled/Trusted Ring-3 components", () => {
  it("formats minor units cleanly without client price math", () => {
    expect(formatMinorUnits(4299, "EUR", "en-US")).toContain("42.99");
    expect(formatMinorUnits(5, "slot", "en-US")).toBe("5 slot");
    // Decimals are the server's, also where the browser rounds a currency for display; three letters alone do not make one.
    expect(formatMinorUnits(4299, "JPY", "en-US")).toBe("¥4,299");
    expect(formatMinorUnits(4299, "KWD", "en-US")).toContain("4.299");
    for (const unit of ["ISK", "HUF", "IDR"]) {
      expect(formatMinorUnits(4299, unit, "en-US")).toContain("42.99");
    }
    expect(formatMinorUnits(150, "kWh", "en-US")).toBe("150 kWh");
    for (const [amount, unit] of [
      [4299, "JPY"],
      [4299, "KWD"],
      [4299, "HUF"],
      [150, "kWh"],
      [123456, "EUR"],
    ] as const) {
      expect(sdkFormatMinorUnits(amount, unit, "de")).toBe(
        formatMinorUnits(amount, unit, "de"),
      );
    }
  });

  it("follows the quality check and unlocks publishing only when the server allows it", async () => {
    const digest = "c".repeat(64);
    let state = "queued";
    const request = vi.fn(async (path: string) => {
      const run = {
        id: "grun-1",
        state,
        candidateDigest: digest,
        error: state === "failed" ? "mobile: axe color-contrast at h1" : null,
      };
      const promotion = { allowed: state === "verified", reason: null };
      if (path.endsWith("/glass/runs") || path.includes("/glass/runs/")) {
        return { run, promotion };
      }
      if (path.includes("/glass/active")) {
        return {
          active: true,
          deployment: {
            activeDigest: "live",
            previousDigest: "old",
            revision: 2,
          },
          rollback: { allowed: false, reason: "auditMissing" },
        };
      }
      return {};
    });
    render(
      <LocaleProvider>
        <TrustedHostShell request={request} tenant="demo" mode="merchant" />
      </LocaleProvider>,
    );
    const promote = screen.getByTestId("trusted-promote-btn");
    const rollback = screen.getByTestId("trusted-rollback-btn");
    fireEvent.change(screen.getAllByRole("textbox")[0], {
      target: { value: "retail@1.0.0" },
    });
    vi.useFakeTimers();
    try {
      fireEvent.click(
        screen.getByRole("button", { name: /^(Build the page|Seite bauen)$/ }),
      );
      await act(() => vi.advanceTimersByTimeAsync(0));
      expect(request).toHaveBeenCalledWith(
        "/api/merchant/commerce/glass/runs",
        expect.not.objectContaining({ sandboxDriver: expect.anything() }),
        "POST",
      );
      expect((promote as HTMLButtonElement).disabled).toBe(true);
      expect((rollback as HTMLButtonElement).disabled).toBe(true);

      state = "failed";
      await act(() => vi.advanceTimersByTimeAsync(5000));
      expect((promote as HTMLButtonElement).disabled).toBe(true);
      expect(screen.getByText("mobile: axe color-contrast at h1")).toBeTruthy();

      // A finished check is not asked for again.
      const calls = request.mock.calls.length;
      await act(() => vi.advanceTimersByTimeAsync(20000));
      expect(request.mock.calls.length).toBe(calls);

      state = "queued";
      fireEvent.click(
        screen.getByRole("button", { name: /^(Build the page|Seite bauen)$/ }),
      );
      await act(() => vi.advanceTimersByTimeAsync(0));
      state = "verified";
      await act(() => vi.advanceTimersByTimeAsync(5000));
      expect((promote as HTMLButtonElement).disabled).toBe(false);
    } finally {
      vi.useRealTimers();
    }
  });

  it.each([
    ["no key", { configured: false }, "GLASS_QA_SIGNING_KEY"],
    [
      "a stopped verifier",
      { configured: true, unansweredSince: "2026-12-22T10:00:00Z" },
      "has not answered since",
    ],
  ])("says why a version waits: %s", async (_case, verifier, expected) => {
    const request = vi.fn(async (path: string) =>
      path.includes("/glass/runs")
        ? {
            run: { id: "g", state: "queued", candidateDigest: "c".repeat(64) },
            promotion: { allowed: false, reason: "auditMissing" },
            verifier,
          }
        : {},
    );
    render(
      <LocaleProvider>
        <TrustedHostShell request={request} tenant="demo" mode="merchant" />
      </LocaleProvider>,
    );
    fireEvent.change(screen.getAllByRole("textbox")[0], {
      target: { value: "retail@1.0.0" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: /^(Build the page|Seite bauen)$/ }),
    );
    const status = await screen.findByTestId("glass-quality-status");
    expect(status.textContent).toContain(expected);
    expect(status.textContent).not.toMatch(/[{}]/);
    const promote = screen.getByTestId("trusted-promote-btn");
    expect((promote as HTMLButtonElement).disabled).toBe(true);
  });

  it("names the locked areas a page would lose and lets them give way only by the word of a person", async () => {
    let digest = "a".repeat(64);
    const request = vi.fn(async (path: string, body?: unknown) => {
      if (path.endsWith("/glass/rollback")) {
        if (!(body as { allowLockedOverride?: boolean }).allowLockedOverride)
          throw responseError("raw", 409, {
            kind: "conflict",
            pointer: "/glass/locked/brandHero, imprint",
          });
        digest = "b".repeat(64);
        return {};
      }
      return {
        active: true,
        deployment: { activeDigest: digest, revision: 2 },
        rollback: { allowed: true },
      };
    });
    render(
      <LocaleProvider>
        <TrustedHostShell request={request} tenant="demo" mode="merchant" />
      </LocaleProvider>,
    );
    await screen.findByText("a".repeat(64));
    expect(screen.queryByRole("checkbox")).toBeNull();
    const back = screen.getByTestId("trusted-rollback-btn");
    fireEvent.click(back);
    expect(
      await screen.findByText(
        /^Locked on the page that is online: brandHero, imprint\./,
      ),
    ).toBeTruthy();
    // Without the word the next try is the same request.
    fireEvent.click(back);
    await waitFor(() =>
      expect((back as HTMLButtonElement).disabled).toBe(false),
    );
    expect(screen.getByText("a".repeat(64))).toBeTruthy();

    fireEvent.click(screen.getByLabelText(/^Replace what is locked/));
    fireEvent.click(back);
    await screen.findByText("b".repeat(64));
    expect(screen.queryByRole("checkbox")).toBeNull();
    const sent = request.mock.calls
      .filter(([path]) => path.endsWith("/glass/rollback"))
      .map(([, body]) => body);
    const asked = { role: "operator", surface: "storefront" };
    expect(sent).toEqual([
      asked,
      asked,
      { ...asked, allowLockedOverride: true },
    ]);
  });

  it("explains a refused page in every language of Studio", () => {
    for (const reason of ["locked", "lockRight", "live"]) {
      const said = [0, 1, 2, 3].map((language) =>
        glassError(`/glass/${reason}/a~1b`, language),
      );
      expect(new Set(said).size).toBe(4);
      for (const text of said) {
        expect(text).toBeTruthy();
        expect(text).not.toMatch(/[{}]/);
        expect(text!.includes("a/b")).toBe(reason !== "live");
      }
    }
    expect(glassError("/glass/somethingElse/x", 0)).toBeUndefined();
    expect(glassError("/package/live/x", 0)).toBeUndefined();
  });

  it("shows only what belongs to the chosen surface when earlier answers arrive late", async () => {
    const late: (() => void)[] = [];
    const run = {
      id: "g",
      state: "queued",
      candidateDigest: "c".repeat(64),
    };
    let measured = false;
    const request = vi.fn(async (path: string) => {
      if (path.includes("/glass/active")) {
        const storefront = path.includes("surface=storefront");
        if (storefront)
          await new Promise<void>((resolve) => late.push(resolve));
        const activeDigest = (storefront ? "a" : "b").repeat(64);
        return { active: true, deployment: { activeDigest, revision: 1 } };
      }
      if (path.endsWith("/glass/runs/g")) {
        measured = true;
        await new Promise<void>((resolve) => late.push(resolve));
      }
      return { run, promotion: { allowed: false, reason: "auditMissing" } };
    });
    render(
      <LocaleProvider>
        <TrustedHostShell request={request} tenant="demo" mode="merchant" />
      </LocaleProvider>,
    );
    fireEvent.change(screen.getAllByRole("textbox")[0], {
      target: { value: "retail@1.0.0" },
    });
    vi.useFakeTimers();
    try {
      fireEvent.click(
        screen.getByRole("button", { name: /^(Build the page|Seite bauen)$/ }),
      );
      await act(() => vi.advanceTimersByTimeAsync(0));
      await act(() => vi.advanceTimersByTimeAsync(5000));
      expect(measured).toBe(true);
      fireEvent.change(screen.getByRole("combobox"), {
        target: { value: "admin" },
      });
      await act(() => vi.advanceTimersByTimeAsync(0));
      expect(document.body.textContent).toContain("b".repeat(64));
      late.forEach((arrive) => arrive());
      await act(() => vi.advanceTimersByTimeAsync(0));
      expect(document.body.textContent).toContain("b".repeat(64));
      expect(document.body.textContent).not.toContain("a".repeat(64));
      expect(screen.queryByTestId("glass-quality-status")).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it("opens the design dock and takes proposals only in the merchant preview", async () => {
    const request = vi.fn(async (path: string) =>
      path.includes("/glass/active")
        ? {
            active: true,
            activeDigest: "art-1",
            frameUrl: "/store-api/commerce/glass/frame/demo/storefront/art",
          }
        : {},
    );
    const cases = [
      { mode: "merchant", handler: vi.fn(), opens: true },
      { mode: "merchant", handler: undefined, opens: false },
      { mode: "storefront", handler: vi.fn(), opens: false },
    ] as const;
    for (const { mode, handler, opens } of cases) {
      const view = render(
        <LocaleProvider>
          <TrustedHostShell
            request={request}
            tenant="demo"
            mode={mode}
            onStudioProposal={handler}
          />
        </LocaleProvider>,
      );
      const frame = (await screen.findByTestId(
        "isolated-glass-iframe",
      )) as HTMLIFrameElement;
      const post = vi.spyOn(frame.contentWindow!, "postMessage");
      fireEvent.load(frame);
      const host = { type: "veyndo.studio.host", mode: "merchant" };
      if (opens) expect(post).toHaveBeenCalledWith(host, "*");
      else expect(post).not.toHaveBeenCalledWith(host, "*");

      const propose = (region: string) =>
        act(() => {
          window.dispatchEvent(
            new MessageEvent("message", {
              source: frame.contentWindow,
              data: {
                type: "veyndo.studio.propose",
                region,
                instruction: "Larger prices",
              },
            }),
          );
        });
      propose("");
      expect(screen.queryByTestId("studio-proposal-banner")).toBeNull();
      propose("receipt");
      const banner = screen.queryByTestId("studio-proposal-banner");
      if (opens) expect(banner?.textContent).toContain("receipt");
      else expect(banner).toBeNull();
      view.unmount();
    }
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

    const { container } = render(
      <LocaleProvider>
        <ControlledWorkspaceRenderer request={request} />
        <TrustedHostShell request={request} tenant="demo" mode="merchant" />
      </LocaleProvider>,
    );

    await waitFor(() =>
      expect(screen.getByText("Inspect ProjectLock")).toBeTruthy(),
    );
    // A merchant reads what happens, not the names the parts have in the code.
    for (const word of [
      "EIS",
      "DAG",
      "CAS",
      "LLM",
      "ActionSpace",
      "Host Shell",
    ])
      expect(container).not.toHaveTextContent(new RegExp(`\\b${word}\\b`));
    fireEvent.click(
      screen.getByRole("button", {
        name: /^(Run this action|Aktion ausführen)$/,
      }),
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
          frameUrl: "/store-api/commerce/glass/frame/demo/storefront/art",
        };
      }
      return {};
    });

    const shell = () => (
      <LocaleProvider>
        <TrustedHostShell
          request={(path) => request(path)}
          tenant="demo"
          mode="storefront"
        />
      </LocaleProvider>
    );
    const view = render(shell());

    const frame = await screen.findByTestId("isolated-glass-iframe");
    expect(frame.getAttribute("sandbox")).toBe("allow-scripts allow-forms");
    expect(frame.getAttribute("sandbox")).not.toContain("allow-same-origin");

    // Hosts hand over a new function with every render; that alone loads nothing again.
    const loads = () =>
      request.mock.calls.filter(([path]) => path.includes("/glass/active"))
        .length;
    expect(loads()).toBe(1);
    view.rerender(shell());
    await act(async () => {});
    expect(loads()).toBe(1);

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
      screen.getByRole("button", {
        name: /^(Run this action|Aktion ausführen)$/,
      }),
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
    const run = { name: /^(Run this action|Aktion ausführen)$/ };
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
    frameUrl: `/store-api/commerce/glass/frame/demo/storefront/${digest}`,
    rollback: { allowed: true },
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
