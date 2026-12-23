/** Numbers with a unit and times on Studio, register and operator screens follow the language of the interface; German shows a comma, a point between thousands and a space before the unit. */
import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fireEvent, render, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import ScenarioReport from "../../../components/intelligence/ui/admin/scenarios/ScenarioReport";
import ModularCommerceManager from "../../../components/orders/ui/admin/modular/ModularCommerceManager";
import RegisterDiscount from "../../../components/pos/ui/admin/pos/RegisterDiscount";
import ShopHealthRoute from "../../../components/studio/ui/admin/health/ShopHealthRoute";
import { newBlock, newPage } from "../../../extensions/apps/site-builder/model";
import { CanvasContext } from "../../../extensions/apps/site-builder/studio/canvas-context";
import ImagePanel from "../../../extensions/apps/site-builder/studio/ImagePanel";
import QualityPanel from "../../../extensions/apps/site-builder/studio/QualityPanel";
import { StudioContext } from "../../src/admin/shell/StudioContext";
import { QueryProvider } from "../../src/kit/query";
import { productSummary } from "../../src/kit/storefront/ProductSummary";
import PlatformInfrastructure from "../../src/platform/PlatformInfrastructure";
import PlatformOperations from "../../src/platform/PlatformOperations";
import PlatformPerformance from "../../src/platform/PlatformPerformance";
import PlatformShopControls from "../../src/platform/PlatformShopControls";
import VisualCanvas from "../../src/shared/canvas/VisualCanvas";
import { LocaleScope } from "../../src/shared/i18n/i18n";

afterEach(() => vi.unstubAllGlobals());

const german = (node: ReactNode) =>
  render(
    <LocaleScope locale="de-DE">
      <QueryProvider scope={String(Math.random())}>{node}</QueryProvider>
    </LocaleScope>,
  );
/** Waits until the page holds each text; the spaces before a unit count as plain ones. */
const shows = (...texts: string[]) =>
  vi.waitFor(() => {
    const page = document.body.textContent!.replace(/[\u00a0\u202f]/g, " ");
    for (const text of texts) expect(page).toContain(text);
  });
/** Answers the reads of an operator screen by the start of their path. */
const answers = (routes: Record<string, unknown>) =>
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: unknown) => {
      const hit = Object.keys(routes).find((path) =>
        String(url).startsWith(path),
      );
      return Response.json(hit ? routes[hit] : {}, { status: hit ? 200 : 404 });
    }),
  );
const objectives = {
  minCalls: 2000,
  errorWarn: 0.001,
  errorBreach: 0.01,
  latencyWarnMs: 1200,
  latencyBreachMs: 2500,
};
const slow = {
  light: "breach",
  calls: 100,
  serverErrors: 0,
  errorRate: 0,
  meanMs: 1042.5,
  maxMs: 3100,
  throttled: 0,
  reasons: [],
};

describe("operator screens", () => {
  const operations = {
    hours: 24,
    sort: "products",
    summary: {
      shops: 1,
      idle: 0,
      healthy: 0,
      degraded: 0,
      breach: 1,
      calls: 100,
      serverErrors: 0,
      throttled: 0,
    },
    matched: 1,
    cut: false,
    elements: [
      {
        id: "big",
        name: "Big",
        status: "active",
        products: 5,
        categories: 1,
        orders: 7,
        health: slow,
      },
    ],
    objectives,
    generatedAt: "2026-12-04T10:00:00Z",
  };

  it("lists the times of the shops", async () => {
    answers({ "/api/platform/operations": operations });
    german(<PlatformOperations token="fixture" onShop={() => {}} />);
    await shows("1.042,5 / 3.100 ms", "1.200", "2.500", "2.000");
  });

  it("lists the slowest shops", async () => {
    answers({ "/api/platform/operations": operations });
    german(<PlatformPerformance token="fixture" />);
    await shows("1.042,5 ms", "3.100 ms");
  });

  it("offers the shares of a plan", async () => {
    const rule = { rate: 20, burst: 40, clientRate: 5, clientBurst: 10 };
    const plan = { store: rule, admin: rule, mcp: rule };
    answers({
      "/api/platform/shops/big/rate-limits": {
        plan: "standard",
        inheritsDefaultPlan: false,
        overrides: {},
        savedOverrides: {},
        overridesExpireAt: null,
        overridesExpired: false,
        effective: plan,
        revision: 4,
        plans: { standard: plan },
        mode: "enforce",
      },
      "/api/platform/shops/big/quotas": {
        dailyAi: null,
        importRows: null,
        effectiveImportRows: 2000000,
        defaultImportRows: 2000000,
        revision: 2,
        usedToday: 3,
        defaults: { dailyAiQuotaDefault: 500 },
      },
      "/api/platform/outbox": { quarantined: [] },
    });
    german(<PlatformShopControls token="fixture" shop="big" />);
    await screen.findByTestId("save-limits");
    const shares = screen
      .getAllByRole("option")
      .map((option) => option.textContent!)
      .filter((text) => text.includes("%"));
    expect(shares.length).toBeGreaterThan(1);
    for (const text of shares) expect(text).toMatch(/^\d+\u00a0%$/);
  });

  it("states what the probes measured", async () => {
    answers({
      "/api/platform/infrastructure": {
        database: { healthy: true, probeMs: 1234, bytes: 1, version: "18" },
        qdrant: { healthy: true, probeMs: 2345 },
        resources: { containerCpuPercent: null },
        pendingEvents: 5678,
        process: {
          poolConnections: 1,
          poolIdle: 1,
          readCache: { decodedHits: 6789, payloadLoads: 7890 },
        },
        channels: [
          {
            channel: "store",
            calls: 1,
            timedCalls: 2,
            totalMs: 3001,
            maxMs: 2900,
          },
        ],
      },
    });
    german(<PlatformInfrastructure token="fixture" />);
    await shows(
      "1.234 ms",
      "2.345 ms",
      "5.678",
      "6.789 / 7.890",
      "1.500,5 / 2.900 ms",
    );
  });
});

describe("Studio", () => {
  it("states the times of the shop", async () => {
    const window = {
      calls: 4000,
      failures: 0,
      serverErrors: 0,
      throttled: 0,
      timedCalls: 2,
      totalMs: 3000,
      maxMs: 3100,
    };
    const step = { due: 0, oldestSeconds: null, failing: 0 };
    const rule = { rate: 20, burst: 40 };
    const request = async () => ({
      hours: 24,
      health: slow,
      usage: { day: window, month: window },
      timeline: [{ ...window, hour: "2026-12-04T10:00:00Z", channel: "store" }],
      rateLimits: {
        plan: "standard",
        effective: { store: rule, admin: rule, mcp: rule },
        overridesExpireAt: null,
      },
      ai: { usedToday: 0, dailyLimit: 10 },
      imports: { rowLimit: 10, active: 0, failed: 0 },
      background: { pending: 0, retrying: 0, quarantined: 0 },
      due: { billingPeriods: step, billingError: null, overdueMarks: step },
      warnings: [],
      objectives,
    });
    german(
      <StudioContext.Provider value={{ request } as never}>
        <ShopHealthRoute />
      </StudioContext.Provider>,
    );
    await shows("1.043 ms", "1.500 ms", "3.100 ms", "1.200", "2.500", "2.000");
    expect(document.querySelector("[title*='4.000']")).not.toBeNull();
  });

  it("states the total of a test order", async () => {
    german(
      <ScenarioReport
        report={
          {
            id: "saved",
            runs: [
              {
                taskId: "run",
                revision: 2,
                state: "completed",
                scenario: {
                  profile: {
                    id: "a",
                    name: "Mia",
                    goal: "Buy",
                    budgetMinor: 1,
                  },
                },
                preview: {
                  scenario: {
                    outcome: "purchased",
                    steps: [],
                    orderId: "order-1",
                    totalMinor: 123450,
                    currency: "EUR",
                    scale: 2,
                  },
                },
              },
            ],
          } as never
        }
      />,
    );
    await shows("1.234,50 €");
  });

  it("states the contrast of a design", async () => {
    const request = async (path: string) =>
      path.endsWith("/design/plan")
        ? {
            directions: [
              {
                id: "editorial",
                label: "Editorial",
                rhythm: "even",
                tokens: { displayFont: "Inter", contrastRatioBody: 7.2 },
              },
            ],
            audits: [{ passed: true, openDecisions: [] }],
          }
        : {};
    german(
      <ModularCommerceManager
        request={request as never}
        headers={{}}
        focusedModelId="rental"
      />,
    );
    fireEvent.change(screen.getByLabelText("Markenname"), {
      target: { value: "Atelier" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: "3 Design-Richtungen erzeugen" }),
    );
    await shows("7,2:1");
  });

  it("offers the shares of a discount at the register", () => {
    const register = {
      cart: { price: { currency: "EUR", currencyScale: 2 } },
    } as never;
    german(<RegisterDiscount register={register} />);
    expect(
      screen.getByRole("button", { name: "10\u00a0%", hidden: true }),
    ).toBeInTheDocument();
  });

  it("states the zoom of the overview", () => {
    german(<VisualCanvas scenes={[]} />);
    expect(document.querySelector("output")!.textContent).toMatch(
      /^\d+\u00a0%$/,
    );
  });

  it("states the contrast and the focal point of a page", async () => {
    const page = { ...newPage("default", "de-DE", "Start"), id: "home" };
    const block = {
      ...newBlock("hero", "de-DE", "Start"),
      image: "https://images.example/hero.jpg",
    };
    page.content.blocks = [block];
    german(
      <CanvasContext.Provider
        value={
          {
            d: { setSelected: () => {}, page },
            breakpoint: "base",
            products: [],
            pages: [],
            writable: true,
            request: async () => ({ elements: [] }),
            announce: () => {},
            shopper: { run: null, setRun: () => {}, findings: [], counts: {} },
          } as never
        }
      >
        <QualityPanel
          page={page as never}
          theme={{ foreground: "#999999", background: "#ffffff" } as never}
        />
        <ImagePanel block={block} onClose={() => {}} />
      </CanvasContext.Provider>,
    );
    await shows("2,8:1");
    expect(
      screen.getByRole("button", { name: /\(50\u00a0%, 50\u00a0%\)/ }),
    ).toBeInTheDocument();
  });
});

it("states the average of the reviews in the shop", async () => {
  render(
    <productSummary.Component
      {...productSummary.schema.parse({
        locale: "de-DE",
        product: {
          id: "lamp",
          name: "Lampe",
          price: 10,
          currency: "EUR",
          stock: 1,
          rating: { average: 4.25, count: 12 },
        },
      })}
    />,
  );
  await shows("4,3 · 12");
});

/** Every screen of Studio, the shop and the apps. */
function screens() {
  const root = resolve(process.cwd(), "..");
  const under = (folder: string) =>
    readdirSync(resolve(root, folder), { recursive: true, encoding: "utf8" })
      .filter((file) => /\.tsx?$/.test(file))
      .map((file) => `${folder}/${file}`)
      .filter((file) => !/\/(tests|node_modules|dist)\//.test(file));
  return ["frontend/src", "components", "extensions/apps"]
    .flatMap(under)
    .map((file) => ({ file, text: readFileSync(resolve(root, file), "utf8") }));
}

it("writes no time without the language of the interface and no unit behind a bare number", () => {
  // These screens of the environments and the bulk exports still have to follow.
  const open = ["ReleaseScenarios.tsx", "BulkExports.tsx", "useValueText.ts"];
  const list = screens();
  expect(list.length).toBeGreaterThan(500);
  const found = (rule: RegExp) =>
    list.filter(({ text }) => rule.test(text)).map(({ file }) => file);
  expect(
    found(/\.toLocale(Date|Time)?String\(\)/).filter(
      (file) => !open.some((name) => file.endsWith(name)),
    ),
  ).toEqual([]);
  // A share or a time comes from the shared measures; a style has no space before its unit.
  expect(
    found(/\}( |&nbsp;)(ms|%)[`"<),\s]|\}%\s*</).filter(
      (file) =>
        !/i18n\.ts$|\/measures\.ts$/.test(file) &&
        !open.some((name) => file.endsWith(name)),
    ),
  ).toEqual([]);
});
