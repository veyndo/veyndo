/** The Studio risk area: the review queue, one assessment with its sources and the confirmed merchant decision, and the risk policy saved under its revision. */
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import RiskView from "../../../components/payments/ui/admin/payments/RiskView";
import { riskWords } from "../../../components/payments/ui/admin/payments/risk-i18n";
import { LocaleProvider } from "../../src/shared/i18n/i18n";

const wrap = (node: React.ReactNode) => {
  localStorage.setItem("rac-locale", "en-GB");
  return render(<LocaleProvider>{node}</LocaleProvider>);
};

const assessment = {
  id: "r1",
  orderId: "o1",
  orderNumber: "10001",
  status: "decided",
  decision: "review",
  review: "open",
  action: "hold",
  score: 70,
  reasons: ["app:shield:review", "rule:unverified_agent_over_limit"],
  sources: [
    { source: "app:shield", score: 70, decision: "review" },
    { source: "app:backup", failed: true, error: "timeout" },
  ],
  signals: {
    agent: { present: true, verified: false, mandate: false },
    velocity: { agent: 2, instrument: 0, customer: 1, chargebacks: 0 },
  },
  guarantee: null,
  outcome: null,
  claim: null,
  amountMinor: 1250,
  currency: "EUR",
  currencyScale: 2,
  revision: 3,
  createdAt: "2026-12-01T08:00:00Z",
  hold: true,
  canReview: true,
};

const policy = {
  enabled: true,
  providers: ["shield"],
  paymentSignals: true,
  thresholds: { review: 65, decline: 90 },
  failure: "review",
  velocityHours: 24,
  rules: [],
};

describe("risk vocabulary", () => {
  it("ships every word in four languages and keeps parameters", () => {
    for (const [key, words] of Object.entries(riskWords)) {
      expect(words, key).toHaveLength(4);
      const params = (text: string) =>
        (text.match(/\{\w+\}/g) ?? []).sort().join();
      for (const word of words)
        expect(params(word), key).toBe(params(words[0]));
    }
  });
});

describe("risk review", () => {
  it("opens an assessment and sends the confirmed decision with its revision", async () => {
    const request = vi.fn(async (path: string, body?: unknown) => {
      if (path === "/api/payments/risk?filter=open")
        return { assessments: [assessment], open: 1 };
      if (path === "/api/payments/risk/settings")
        return {
          policy,
          revision: 4,
          signals: [{ name: "risk_agent_present", type: "bool" }],
        };
      if (path === "/api/payments/risk/r1/review") return { id: "r1", body };
      if (path === "/api/payments/risk/r1") return assessment;
      throw new Error(path);
    });
    const onOrder = vi.fn();
    wrap(<RiskView request={request as never} onOrder={onOrder} />);
    fireEvent.click(await screen.findByRole("button", { name: "Open" }));
    expect(await screen.findByText("app:backup · failed")).toBeTruthy();
    expect(screen.getByText("unverified agent · no mandate")).toBeTruthy();
    expect(
      screen.getByText("agent 2 · card 0 · customer 1 · chargebacks 0"),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Decline" }));
    fireEvent.click(await screen.findByRole("button", { name: "Confirm" }));
    await waitFor(() =>
      expect(request).toHaveBeenCalledWith(
        "/api/payments/risk/r1/review",
        { decision: "decline", revision: 3 },
        "POST",
      ),
    );
  });

  it("adds a rule and saves the policy under its revision", async () => {
    const request = vi.fn(
      async (path: string, _body?: unknown, _method?: string) => {
        if (path === "/api/payments/risk?filter=open")
          return { assessments: [], open: 0 };
        if (path === "/api/payments/risk/settings")
          return {
            policy,
            revision: 4,
            signals: [{ name: "risk_agent_present", type: "bool" }],
          };
        return {};
      },
    );
    wrap(<RiskView request={request as never} onOrder={vi.fn()} />);
    fireEvent.click(await screen.findByRole("button", { name: "Add rule" }));
    fireEvent.click(screen.getByRole("button", { name: "Save policy" }));
    await waitFor(() =>
      expect(request).toHaveBeenCalledWith(
        "/api/payments/risk/settings",
        expect.objectContaining({ revision: 4 }),
        "PUT",
      ),
    );
    const saved = request.mock.calls.find(
      (c) => c[0] === "/api/payments/risk/settings" && c[2] === "PUT",
    ) as unknown as [
      string,
      {
        policy: typeof policy & {
          rules: { condition: unknown; decision: string }[];
        };
      },
    ];
    expect(saved[1].policy.rules[0]).toMatchObject({
      decision: "review",
      condition: {
        type: "andContainer",
        config: {
          children: [
            {
              type: "orderCustomField",
              config: {
                renderedField: { name: "risk_agent_present", type: "bool" },
                operator: "=",
                renderedFieldValue: true,
              },
            },
          ],
        },
      },
    });
  });
});

describe("risk review navigation and policy fields", () => {
  it("cancels an approval, approves after confirmation, opens the order, goes back and edits every policy field", async () => {
    let failSave = true;
    const request = vi.fn(
      async (path: string, _body?: unknown, method?: string) => {
        if (path === "/api/payments/risk?filter=open")
          return { assessments: [assessment], open: 1 };
        if (path === "/api/payments/risk") return { assessments: [], open: 0 };
        if (path === "/api/payments/risk/settings" && method === "PUT") {
          if (failSave) {
            failSave = false;
            throw new Error("stale revision");
          }
          return {};
        }
        if (path === "/api/payments/risk/settings")
          return {
            policy: { ...policy, providers: [] },
            revision: 4,
            signals: [],
          };
        if (path === "/api/payments/risk/r1/review")
          throw new Error("already reviewed");
        if (path === "/api/payments/risk/r1") return assessment;
        if (path === "/api/payments/risk/missing") throw new Error("not found");
        throw new Error(path);
      },
    );
    const onOrder = vi.fn();
    wrap(<RiskView request={request as never} onOrder={onOrder} />);
    fireEvent.click(await screen.findByRole("button", { name: "Open" }));
    fireEvent.click(await screen.findByRole("button", { name: "Approve" }));
    fireEvent.click(await screen.findByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("button", { name: "Confirm" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Approve" }));
    fireEvent.click(await screen.findByRole("button", { name: "Confirm" }));
    expect(await screen.findByText("already reviewed")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Order 10001" }));
    expect(onOrder).toHaveBeenCalledWith("o1");
    fireEvent.click(screen.getByRole("button", { name: "Back" }));

    fireEvent.change(
      await screen.findByRole("combobox", { name: "Review queue" }),
      {
        target: { value: "all" },
      },
    );
    await waitFor(() =>
      expect(request).toHaveBeenCalledWith("/api/payments/risk"),
    );
    fireEvent.click(screen.getByRole("button", { name: "Refresh" }));

    fireEvent.click(
      await screen.findByRole("checkbox", { name: "Assess payments" }),
    );
    fireEvent.change(
      screen.getByLabelText("Risk provider apps (IDs, comma separated)"),
      { target: { value: "shield, , backup " } },
    );
    fireEvent.click(
      screen.getByRole("checkbox", {
        name: "Use the payment provider's risk signals",
      }),
    );
    fireEvent.change(screen.getByLabelText("Review from score"), {
      target: { value: "55" },
    });
    fireEvent.change(screen.getByLabelText("Decline from score"), {
      target: { value: "95" },
    });
    fireEvent.change(screen.getByLabelText("When a provider fails"), {
      target: { value: "decline" },
    });
    fireEvent.change(screen.getByLabelText("Velocity window (hours)"), {
      target: { value: "48" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Add rule" }));
    fireEvent.change(screen.getByLabelText("Reason code"), {
      target: { value: "big_basket" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save policy" }));
    expect(await screen.findByText("stale revision")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Save policy" }));
    expect(await screen.findByText("Policy saved.")).toBeTruthy();
    const saved = request.mock.calls.filter(
      (c) => c[0] === "/api/payments/risk/settings" && c[2] === "PUT",
    )[1] as unknown as [string, { policy: Record<string, any> }];
    expect(saved[1].policy).toMatchObject({
      enabled: false,
      providers: ["shield", "backup"],
      paymentSignals: false,
      thresholds: { review: 55, decline: 95 },
      failure: "decline",
      velocityHours: 48,
    });
    expect(saved[1].policy.rules[0].reason).toBe("big_basket");
  });
});
