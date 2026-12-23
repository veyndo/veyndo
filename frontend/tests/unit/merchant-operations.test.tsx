/** Merchant shop health and import centre: measured numbers and warnings shown as served, chunked upload with resume, confirmed publication and rejected rows as safe CSV. */
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { LocaleScope } from "../../src/shared/i18n/i18n";
import { StudioContext } from "../../src/admin/shell/StudioContext";
import ShopHealthRoute, {
  summarize,
} from "../../../components/studio/ui/admin/health/ShopHealthRoute";
import ImportsRoute from "../../../components/studio/ui/admin/imports/ImportsRoute";
import {
  chunkOffsets,
  errorText,
  parseRows,
  progressOf,
  rejectedCsv,
  type ImportJob,
} from "../../../components/studio/ui/admin/imports/import-model";

const window = {
  calls: 1000,
  failures: 12,
  serverErrors: 2,
  throttled: 5,
  timedCalls: 1000,
  totalMs: 40000,
  maxMs: 900,
};
const health = {
  hours: 24,
  health: {
    light: "degraded",
    calls: 1000,
    errorRate: 0.002,
    meanMs: 40,
    maxMs: 900,
  },
  usage: { day: window, month: { ...window, calls: 30000 } },
  timeline: [
    {
      hour: "2026-12-04T09:00:00Z",
      channel: "store-api",
      calls: 600,
      failures: 2,
      timedCalls: 600,
      totalMs: 24000,
      maxMs: 900,
    },
    {
      hour: "2026-12-04T09:00:00Z",
      channel: "admin",
      calls: 100,
      failures: 10,
      timedCalls: 100,
      totalMs: 5000,
      maxMs: 200,
    },
    {
      hour: "2026-12-04T10:00:00Z",
      channel: "store-api",
      calls: 300,
      failures: 0,
      timedCalls: 300,
      totalMs: 11000,
      maxMs: 120,
    },
  ],
  rateLimits: {
    plan: "standard",
    effective: {
      store: { rate: 50, burst: 100 },
      admin: { rate: 20, burst: 40 },
      mcp: { rate: 5, burst: 10 },
    },
    overridesExpireAt: "2026-12-05T10:00:00Z",
  },
  ai: { usedToday: 450, dailyLimit: 500 },
  imports: { rowLimit: 2000000, active: 1, failed: 0 },
  background: { pending: 3, retrying: 0, quarantined: 0 },
  due: {
    billingPeriods: { due: 2, oldestSeconds: 7300, failing: 1 },
    billingError: "price rule missing",
    overdueMarks: { due: 0, oldestSeconds: null, failing: 0 },
  },
  warnings: [
    { kind: "aiQuota", severity: "warning", value: 450, limit: 500 },
    { kind: "objectives", severity: "warning", value: 0, limit: 0 },
    { kind: "billingPeriods", severity: "warning", value: 2, limit: 2 },
  ],
  objectives: {
    errorWarn: 0.001,
    errorBreach: 0.01,
    latencyWarnMs: 120,
    latencyBreachMs: 250,
    minCalls: 20,
  },
};
const studio = (
  request: unknown,
  access = ["catalog.read", "catalog.write", "overview.read"],
) =>
  ({
    request,
    liveRequest: request,
    workspace: "shop-a",
    access,
    auth: { identity: { user: { id: "user-me" } } },
  }) as any;
const view = (node: React.ReactNode, value: any) => (
  <LocaleScope locale="en-GB">
    <StudioContext.Provider value={value}>{node}</StudioContext.Provider>
  </LocaleScope>
);

it("shows the shop's measured health, limits and warnings", async () => {
  const request = vi.fn(async () => health);
  render(view(<ShopHealthRoute />, studio(request)));
  expect(await screen.findByText("Degraded")).toBeTruthy();
  expect(request).toHaveBeenCalledWith("/api/merchant/health?hours=24");
  expect(screen.getByText("AI attempts: 450 of 500 used today.")).toBeTruthy();
  expect(screen.getByText("0.20 %")).toBeTruthy();
  expect(screen.getByText(/Temporary limits until/)).toBeTruthy();
  const warnings = screen.getByTestId("shop-health-warnings");
  expect(within(warnings).getAllByRole("listitem")).toHaveLength(3);
  expect(
    within(warnings).getByText(/^2 billing periods are over but not closed/),
  ).toBeTruthy();
  const due = screen.getByTestId("shop-health-due");
  expect(
    within(due).getByText("2 billing periods to close · 1 failing"),
  ).toBeTruthy();
  expect(within(due).getByText("Last reason: price rule missing")).toBeTruthy();
});

it("states a failed health read and retries", async () => {
  const request = vi
    .fn()
    .mockRejectedValueOnce(new Error("down"))
    .mockResolvedValue(health);
  render(view(<ShopHealthRoute />, studio(request)));
  await userEvent
    .setup()
    .click(await screen.findByRole("button", { name: "Try again" }));
  expect(await screen.findByText("Degraded")).toBeTruthy();
});

const job = (
  state: ImportJob["state"],
  rows: Partial<ImportJob["rows"]> = {},
): ImportJob => ({
  id: `job-${state}`,
  state,
  source: `${state}.ndjson`,
  rows: { total: 0, valid: 0, invalid: 0, published: 0, ...rows },
  error: null,
  createdAt: "2026-12-04T09:00:00Z",
  updatedAt: "2026-12-04T09:00:00Z",
  finishedAt: null,
  approvedBy: null,
});

it("uploads in chunks, resumes after the stored rows and validates", async () => {
  const half = job("uploading", { total: 2 });
  const calls: [string, any][] = [];
  const request = vi.fn(async (path: string, body?: any) => {
    calls.push([path, body]);
    if (path === "/api/merchant/catalog-imports" && body === undefined)
      return { elements: [half], rowLimit: 10, uploadChunk: 2 };
    if (path.includes("/errors")) return { elements: [], nextCursor: null };
    if (path.endsWith("/rows"))
      return {
        ...half,
        rows: { ...half.rows, total: body.offset + body.rows.length },
      };
    return half;
  });
  const u = userEvent.setup();
  render(view(<ImportsRoute />, studio(request)));
  await u.click(await screen.findByRole("button", { name: "Resume upload" }));
  const text = [1, 2, 3, 4, 5]
    .map((n) => JSON.stringify({ id: `p${n}` }))
    .join("\n");
  await u.upload(
    screen.getByTestId("import-file"),
    new File([text], "chairs.ndjson"),
  );
  await u.click(screen.getByRole("button", { name: "Upload" }));
  await waitFor(() =>
    expect(calls.some(([p]) => p.endsWith("/validate"))).toBe(true),
  );
  const uploads = calls
    .filter(([p]) => p.endsWith("/rows"))
    .map(([, b]) => b.offset);
  expect(uploads).toEqual([2, 4]);
  expect(
    calls.some(([p, b]) => p === "/api/merchant/catalog-imports" && b),
  ).toBe(false);
});

it("refuses a file above the shop's row limit before uploading", async () => {
  const request = vi.fn(async () => ({
    elements: [],
    rowLimit: 2,
    uploadChunk: 1000,
  }));
  const u = userEvent.setup();
  render(view(<ImportsRoute />, studio(request)));
  await screen.findByText("No imports yet.");
  await u.upload(
    screen.getByTestId("import-file"),
    new File(["[{},{},{}]"], "x.json"),
  );
  await u.click(screen.getByRole("button", { name: "Upload" }));
  expect(
    await screen.findByText(
      "The file has 3 rows; this shop allows 2 per import.",
    ),
  ).toBeTruthy();
  expect(request.mock.calls.every((c: unknown[]) => c.length === 1)).toBe(true);
});

it("publishes only after confirmation and hides writes without catalogue write access", async () => {
  const prepared = job("prepared", { total: 3, valid: 2, invalid: 1 });
  const request = vi.fn(async (path: string) =>
    path === "/api/merchant/catalog-imports"
      ? { elements: [prepared], rowLimit: 10, uploadChunk: 2 }
      : path.includes("/errors")
        ? {
            elements: [
              {
                row: 2,
                productId: null,
                productNumber: "=SUM(A1)",
                errors: ["Price missing"],
              },
            ],
            nextCursor: null,
          }
        : prepared,
  );
  const u = userEvent.setup();
  const { unmount } = render(view(<ImportsRoute />, studio(request)));
  await u.click(await screen.findByTestId("import-publish"));
  expect(request).not.toHaveBeenCalledWith(
    expect.stringContaining("/publish"),
    expect.anything(),
  );
  await u.click(screen.getByTestId("import-confirm"));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      `/api/merchant/catalog-imports/${prepared.id}/publish`,
      { approve: true },
    ),
  );
  await u.click(screen.getByRole("button", { name: "prepared.ndjson" }));
  expect(await screen.findByText("Price missing")).toBeTruthy();
  unmount();
  render(view(<ImportsRoute />, studio(request, ["catalog.read"])));
  expect(await screen.findByText(/needs catalogue write access/)).toBeTruthy();
  expect(screen.queryByTestId("import-publish")).toBeNull();
});

it("names who approved an import and never shows an account number", async () => {
  const request = vi.fn(async (path: string) => {
    if (path === "/api/workspace/members")
      return { members: [{ id: "4f1c9a", name: "Mara Lindqvist" }] };
    if (path.includes("/errors")) return { elements: [], nextCursor: null };
    return {
      elements: ["4f1c9a", "user-me", "77aa01"].map((approvedBy) => ({
        ...job("published", { total: 1, valid: 1 }),
        id: approvedBy,
        approvedBy,
      })),
      rowLimit: 10,
      uploadChunk: 2,
    };
  });
  const lines = async () =>
    within(await screen.findByTestId("import-table"))
      .getAllByText(/^Approved by/)
      .map((line) => line.textContent);
  const manager = render(
    view(
      <ImportsRoute />,
      studio(request, ["catalog.read", "catalog.write", "team.manage"]),
    ),
  );
  await screen.findByText("Approved by Mara Lindqvist");
  expect(await lines()).toEqual([
    "Approved by Mara Lindqvist",
    "Approved by you",
    "Approved by a member of the team",
  ]);
  manager.unmount();
  request.mockClear();
  render(view(<ImportsRoute />, studio(request)));
  expect(await lines()).toEqual([
    "Approved by a member of the team",
    "Approved by you",
    "Approved by a member of the team",
  ]);
  expect(request).not.toHaveBeenCalledWith("/api/workspace/members");
});

it("parses, chunks, measures progress and writes safe CSV", () => {
  expect(parseRows('[{"id":"a"},{"id":"b"}]')).toEqual({
    rows: [{ id: "a" }, { id: "b" }],
  });
  expect(parseRows('{"id":"a"}\n\n{"id":"b"}\n')).toEqual({
    rows: [{ id: "a" }, { id: "b" }],
  });
  expect(parseRows('{"id":"a"}\nnot json')).toEqual({ line: 2 });
  expect(parseRows("[1]")).toEqual({ line: 1 });
  expect(parseRows("")).toEqual({ line: 1 });
  expect(chunkOffsets(2500, 0, 1000)).toEqual([0, 1000, 2000]);
  expect(chunkOffsets(2500, 2000, 1000)).toEqual([2000]);
  expect(chunkOffsets(10, 10, 4)).toEqual([]);
  expect(
    progressOf(job("validating", { total: 10, valid: 4, invalid: 1 })),
  ).toBe(0.5);
  expect(progressOf(job("publishing", { valid: 4, published: 1 }))).toBe(0.25);
  expect(progressOf(job("published"))).toBe(1);
  expect(progressOf(job("uploading"))).toBe(0);
  expect(
    rejectedCsv([
      {
        row: 0,
        productId: null,
        productNumber: "=1+1",
        errors: ["a, b", 'say "x"'],
      },
    ]),
  ).toBe(
    'row,productId,productNumber,errors\n1,,\'=1+1,"[""a, b"",""say \\""x\\""""]"',
  );
  expect(errorText(["a", { detail: "b" }])).toBe("a; b");
  const s = summarize(health.timeline as any);
  expect(s.hours).toEqual([
    ["2026-12-04T09:00:00Z", 700],
    ["2026-12-04T10:00:00Z", 300],
  ]);
  expect(s.channels[0][0]).toBe("store-api");
});
