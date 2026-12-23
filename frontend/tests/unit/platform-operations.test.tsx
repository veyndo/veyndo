/** Operator operations views: server numbers rendered without invention, confirmed and recorded controls, and the pure helpers behind them. */
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import PlatformOperations from "../../src/platform/PlatformOperations";
import PlatformShopControls, {
  instantToLocal,
  localToInstant,
  throttleOverrides,
} from "../../src/platform/PlatformShopControls";
import PlatformQuality, { outcome } from "../../src/platform/PlatformQuality";
import PlatformCapacity from "../../src/platform/PlatformCapacity";
import { detailText, protocolPath } from "../../src/platform/PlatformProtocol";
import { bytes, duration, share } from "../../src/platform/operations-api";

afterEach(() => vi.unstubAllGlobals());

type Route = [RegExp, unknown, number?];
function transport(routes: Route[]) {
  const fetcher = vi.fn(async (url: unknown, _init?: RequestInit) => {
    const hit = routes.find(([r]) => r.test(String(url)));
    return new Response(JSON.stringify(hit?.[1] ?? {}), {
      status: hit?.[2] ?? (hit ? 200 : 404),
      headers: { "Content-Type": "application/json" },
    });
  });
  vi.stubGlobal("fetch", fetcher);
  return fetcher;
}
const health = (light: string, calls: number) => ({
  light,
  calls,
  serverErrors: light === "breach" ? 9 : 0,
  errorRate: calls ? (light === "breach" ? 0.09 : 0) : null,
  meanMs: calls ? 42.5 : null,
  maxMs: calls ? 300 : 0,
  throttled: 0,
  reasons: light === "breach" ? ["errors"] : [],
});
const operations = {
  hours: 24,
  sort: "products",
  summary: {
    shops: 2,
    idle: 1,
    healthy: 0,
    degraded: 0,
    breach: 1,
    calls: 100,
    serverErrors: 9,
    throttled: 0,
  },
  matched: 2,
  cut: false,
  elements: [
    {
      id: "big-shop",
      name: "Big",
      status: "active",
      products: 50000,
      categories: 1200,
      orders: 7,
      health: health("breach", 100),
    },
    {
      id: "quiet-shop",
      name: "Quiet",
      status: "active",
      products: 3,
      categories: 1,
      orders: 0,
      health: health("idle", 0),
    },
  ],
  objectives: {
    minCalls: 20,
    errorWarn: 0.001,
    errorBreach: 0.01,
    latencyWarnMs: 120,
    latencyBreachMs: 250,
  },
  generatedAt: "2026-12-04T10:00:00Z",
};

it("lists shops with their light and sends window, sort and filter to the server", async () => {
  const f = transport([[/\/api\/platform\/operations/, operations]]),
    u = userEvent.setup(),
    open = vi.fn();
  render(<PlatformOperations token="fixture" onShop={open} />, {
    wrapper: LocaleProvider,
  });
  const table = await screen.findByTestId("operations-table");
  expect(within(table).getByText("Objective missed")).toBeTruthy();
  expect(within(table).getByText("Too little traffic")).toBeTruthy();
  expect(within(table).getByText("9.0 %")).toBeTruthy();
  await u.selectOptions(screen.getByLabelText("Sort by"), "errors");
  await waitFor(() =>
    expect(String(f.mock.calls.at(-1)?.[0])).toContain("sort=errors"),
  );
  await u.selectOptions(screen.getByLabelText("Status"), "breach");
  await waitFor(() =>
    expect(String(f.mock.calls.at(-1)?.[0])).toContain("light=breach"),
  );
  await u.click(within(table).getAllByRole("button")[0]);
  expect(open).toHaveBeenCalledWith("big-shop");
});

it("shows an error with retry and an empty state", async () => {
  transport([[/\/api\/platform\/operations/, {}, 500]]);
  render(<PlatformOperations token="fixture" onShop={() => {}} />, {
    wrapper: LocaleProvider,
  });
  expect(await screen.findByText("The data could not be loaded.")).toBeTruthy();
  transport([
    [
      /\/api\/platform\/operations/,
      { ...operations, elements: [], matched: 0 },
    ],
  ]);
  await userEvent
    .setup()
    .click(screen.getByRole("button", { name: "Try again" }));
  expect(await screen.findByText("No shops match.")).toBeTruthy();
});

const rule = { rate: 20, burst: 40, clientRate: 5, clientBurst: 10 };
const limits = {
  plan: "standard",
  inheritsDefaultPlan: false,
  overrides: {},
  savedOverrides: {},
  overridesExpireAt: null,
  overridesExpired: false,
  effective: { store: rule, admin: rule, mcp: rule },
  revision: 4,
  plans: {
    starter: { store: rule, admin: rule, mcp: rule },
    standard: { store: rule, admin: rule, mcp: rule },
  },
  mode: "enforce",
};
const quotas = {
  dailyAi: null,
  importRows: null,
  effectiveImportRows: 2000000,
  defaultImportRows: 2000000,
  revision: 2,
  usedToday: 3,
  defaults: { dailyAiQuotaDefault: 500 },
};

it("purges the cache only after the shop ID and a reason are confirmed", async () => {
  const f = transport([
      [/rate-limits/, limits],
      [/quotas/, quotas],
      [/\/api\/platform\/outbox\?/, { quarantined: [] }],
      [/cache\/purge/, { purged: true }],
    ]),
    u = userEvent.setup();
  render(<PlatformShopControls token="fixture" shop="big-shop" />, {
    wrapper: LocaleProvider,
  });
  await screen.findByText("No quarantined events.");
  await u.selectOptions(screen.getByTestId("purge-scope"), "product");
  expect((screen.getByTestId("purge") as HTMLButtonElement).disabled).toBe(
    true,
  );
  await u.type(screen.getByLabelText("Product ID"), "p-1");
  await u.click(screen.getByTestId("purge"));
  const confirm = screen.getByTestId("confirm-action") as HTMLButtonElement;
  expect(confirm.disabled).toBe(true);
  await u.type(screen.getByLabelText(/Reason/), "stale price");
  await u.type(screen.getByLabelText(/Type the shop ID/), "wrong");
  expect(confirm.disabled).toBe(true);
  await u.clear(screen.getByLabelText(/Type the shop ID/));
  await u.type(screen.getByLabelText(/Type the shop ID/), "big-shop");
  await u.click(confirm);
  expect(
    await screen.findByText("Purged on every replica and recorded."),
  ).toBeTruthy();
  const call = f.mock.calls.find(([url]) =>
    String(url).includes("cache/purge"),
  );
  expect(JSON.parse(String(call?.[1]?.body))).toEqual({
    scope: "product",
    id: "p-1",
    reason: "stale price",
    confirmShopId: "big-shop",
  });
});

it("reports a revision conflict instead of overwriting", async () => {
  transport([
    [/rate-limits/, limits],
    [/quotas/, quotas],
    [/\/api\/platform\/outbox\?/, { quarantined: [] }],
  ]);
  const u = userEvent.setup();
  render(<PlatformShopControls token="fixture" shop="big-shop" />, {
    wrapper: LocaleProvider,
  });
  await screen.findByTestId("save-limits");
  transport([
    [
      /rate-limits/,
      { errors: [{ detail: "Rate limit revision changed" }] },
      409,
    ],
  ]);
  await u.click(screen.getByTestId("save-limits"));
  await u.type(screen.getByLabelText(/Reason/), "plan upgrade");
  await u.type(screen.getByLabelText(/Type the shop ID/), "big-shop");
  await u.click(screen.getByTestId("confirm-action"));
  expect(
    await screen.findByText(
      "Someone changed this in the meantime. Reload and try again.",
    ),
  ).toBeTruthy();
});

it("sends the reason with the limits and with the quotas", async () => {
  const answers = transport([
    [/rate-limits/, limits],
    [/quotas/, quotas],
    [/\/api\/platform\/outbox\?/, { quarantined: [] }],
  ]);
  const u = userEvent.setup();
  render(<PlatformShopControls token="fixture" shop="big-shop" />, {
    wrapper: LocaleProvider,
  });
  await u.click(await screen.findByTestId("save-limits"));
  await u.type(screen.getByLabelText(/Reason/), "launch week");
  await u.type(screen.getByLabelText(/Type the shop ID/), "big-shop");
  await u.click(screen.getByTestId("confirm-action"));
  await waitFor(() =>
    expect(
      answers.mock.calls
        .filter(([, init]) => init?.method === "PUT")
        .map(([path, init]) => [
          String(path).split("/").at(-1),
          JSON.parse(String(init?.body)).reason,
        ]),
    ).toEqual([
      ["rate-limits", "launch week"],
      ["quotas", "launch week"],
    ]),
  );
});

it("states missing quality and cost sources instead of inventing them", async () => {
  transport([
    [/quality/, { configured: false, deployedCommit: null }],
    [
      /capacity/,
      {
        days: 30,
        processes: { processes: 2, slots: 8, httpReplicas: 1 },
        draining: false,
        connectionBudget: { clusterBudget: 80, processWeight: 12 },
        autoscaling: {
          reported: false,
          observedReplicasMin: 1,
          observedReplicasMax: 2,
        },
        database: {
          bytes: 1048576,
          growthBytesPerDay: null,
          largestTables: [],
        },
        samples: [],
        requestsPerDay: [],
        cost: null,
        costPerMillionRequests: null,
      },
    ],
  ]);
  render(
    <>
      <PlatformQuality token="fixture" />
      <PlatformCapacity token="fixture" />
    </>,
    { wrapper: LocaleProvider },
  );
  expect(
    await screen.findByText(/Not configured: set QUALITY_GITHUB_REPO/),
  ).toBeTruthy();
  expect(await screen.findByText(/states no monthly cost/)).toBeTruthy();
  expect(screen.getByText(/Observed replicas in the window: 1–2/)).toBeTruthy();
  expect(screen.getByText("1.0 MB")).toBeTruthy();
});

it("derives throttles, expiries, outcomes and protocol queries", () => {
  const t = throttleOverrides({ store: rule, admin: rule, mcp: rule }, 25);
  expect(t.store).toEqual({
    rate: 5,
    burst: 10,
    clientRate: 1.3,
    clientBurst: 2.5,
  });
  expect(
    throttleOverrides(
      { store: { ...rule, rate: 0.2 }, admin: rule, mcp: rule },
      1,
    ).store.rate,
  ).toBe(0.1);
  expect(localToInstant("")).toBeNull();
  const local = instantToLocal("2026-12-05T10:30:00Z");
  expect(localToInstant(local)).toBe("2026-12-05T10:30:00.000Z");
  expect(outcome("in_progress", null)).toEqual(["running", "warning"]);
  expect(outcome("completed", "success")[0]).toBe("success");
  expect(outcome("completed", "cancelled")[0]).toBe("cancelled");
  expect(outcome("completed", "failure")[0]).toBe("failure");
  expect(protocolPath("cache.", " big-shop ", 9)).toBe(
    "/api/platform/audit?limit=50&action=cache.&shop=big-shop&before=9",
  );
  expect(detailText({ scope: "product", id: null, reason: "x" })).toBe(
    "scope: product · reason: x",
  );
  expect(duration(30)).toBe("30 s");
  expect(duration(7200)).toBe("2.0 h");
  expect(duration(null)).toBe("—");
  expect(bytes(2048)).toBe("2.0 KB");
  expect(share(0.0005)).toBe("0.05 %");
});
