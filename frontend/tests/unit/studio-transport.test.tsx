/** Real transport construction: tenant/staging isolation, JSON/uploads and localized failures. */
import { describe, it, expect, vi } from "vitest";
import { renderHook, act, waitFor } from "@testing-library/react";
import {
  createStudioRequest,
  requestScope,
  useStudioRequests,
} from "../../src/admin/shell/requests";
import { useServerHealth } from "../../src/admin/shell/useServerHealth";
import { useStudioNavigation } from "../../src/admin/shell/navigation";
import { LocaleProvider, locales, useLocale } from "../../src/shared/i18n/i18n";
import { useStudio } from "../../src/admin/shell/StudioContext";
import { useStorefront } from "../../src/storefront/shell/StorefrontContext";
import type { ApiPath } from "../../src/kit/api";
import { openDocuments } from "../../src/shared/merge/merge";
// Transport tests use synthetic paths; the catalogue check is for screens.
const items = "/api/items" as ApiPath;
const upload = "/api/upload" as ApiPath;
describe("Studio transport", () => {
  it("gives a missing request function no scope and a wrapper its own", () => {
    expect(requestScope(undefined)).toBe("");
    const wrapper = async () => ({});
    expect(requestScope(wrapper)).toMatch(/^function:/);
    expect(requestScope(wrapper)).toBe(requestScope(wrapper));
    expect(requestScope(async () => ({}))).not.toBe(requestScope(wrapper));
  });
  it("preserves tenant, principal, locale and explicit method", async () => {
    const fetcher = vi
      .fn()
      .mockResolvedValue({ ok: true, json: async () => ({ revision: 7 }) });
    vi.stubGlobal("fetch", fetcher);
    const api = createStudioRequest("token-fixture", "tenant-a", "de-DE");
    expect(await api(items)).toEqual({ revision: 7 });
    await api(items, { revision: 6 });
    await api(items, null, "DELETE");
    expect(fetcher.mock.calls.map((c) => c[1].method)).toEqual([
      "GET",
      "POST",
      "DELETE",
    ]);
    expect(fetcher.mock.calls[0][1]).toMatchObject({
      body: undefined,
    });
    expect(
      Object.fromEntries(new Headers(fetcher.mock.calls[0][1].headers)),
    ).toMatchObject({
      authorization: "Bearer token-fixture",
      "x-tenant": "tenant-a",
      "x-commerce-locale": "de-DE",
    });
    expect(fetcher.mock.calls[1][1].body).toBe('{"revision":6}');
  });
  it("hands on the documents that wait for a person, and nothing for any other refusal", async () => {
    const documents = [{ key: "app", revision: 4, conflicts: [] }];
    const refused = (problem: object) =>
      vi.fn().mockResolvedValue({
        ok: false,
        status: 409,
        json: async () => ({ errors: [{ status: 409, ...problem }] }),
      });
    const api = createStudioRequest("token-fixture", "tenant-a", "de-DE");
    vi.stubGlobal("fetch", refused({ kind: "merge_conflict", documents }));
    expect(openDocuments(await api(items).catch((e) => e))).toEqual(documents);
    vi.stubGlobal("fetch", refused({ kind: "revision_conflict" }));
    expect(openDocuments(await api(items).catch((e) => e))).toBeUndefined();
  });
  it("preserves a stable job idempotency key across retries and omits empty options", async () => {
    const fetcher = vi.fn().mockResolvedValue({
      ok: true,
      json: async () => ({ jobId: "job-fixture" }),
    });
    vi.stubGlobal("fetch", fetcher);
    const api = createStudioRequest("token-fixture", "tenant-a", "de-DE");
    for (let attempt = 0; attempt < 2; attempt++)
      await api(
        "/api/apps/marketplaces/actions/sync",
        { connectionId: "seller-fixture", kind: "orders" },
        "POST",
        { idempotencyKey: "stable-job-fixture" },
      );
    await api(
      "/api/apps/marketplaces/actions/sync",
      { connectionId: "seller-fixture", kind: "orders" },
      "POST",
      {},
    );
    for (const call of fetcher.mock.calls.slice(0, 2))
      expect(Object.fromEntries(new Headers(call[1].headers))).toMatchObject({
        "idempotency-key": "stable-job-fixture",
        "x-tenant": "tenant-a",
        authorization: "Bearer token-fixture",
      });
    expect(
      new Headers(fetcher.mock.calls[2][1].headers).has("idempotency-key"),
    ).toBe(false);
  });
  it("lets the browser set multipart boundaries", async () => {
    const fetcher = vi
      .fn()
      .mockResolvedValue({ ok: true, json: async () => ({}) });
    vi.stubGlobal("fetch", fetcher);
    const form = new FormData();
    form.append("file", new Blob(["test"]), "datasheet.txt");
    await createStudioRequest("t", "a", "en-GB")(upload, form);
    expect(fetcher.mock.calls[0][1].body).toBe(form);
    expect(
      new Headers(fetcher.mock.calls[0][1].headers).has("content-type"),
    ).toBe(false);
  });
  it.each([{ errors: [{ detail: "Invalid credentials" }] }, {}])(
    "rejects responses with localized diagnostic %#",
    async (body) => {
      vi.stubGlobal(
        "fetch",
        vi.fn().mockResolvedValue({
          ok: false,
          status: 401,
          statusText: "Unauthorized",
          json: async () => body,
        }),
      );
      await expect(
        createStudioRequest("t", "a", "en-GB")(items),
      ).rejects.toMatchObject({
        status: 401,
        diagnostic: body.errors?.[0]?.detail ?? "Unauthorized",
      });
    },
  );
  it("keeps live operations live and scopes staging operations", async () => {
    const fetcher = vi
      .fn()
      .mockResolvedValue({ ok: true, json: async () => ({}) });
    vi.stubGlobal("fetch", fetcher);
    const { result, rerender } = renderHook(
      ({ stage }) => useStudioRequests("t", "live", stage, "en-GB"),
      { initialProps: { stage: "" } },
    );
    expect(result.current.request).toBe(result.current.liveRequest);
    rerender({ stage: "stage" });
    await result.current.request(items, { revision: 1 }, "POST", {
      idempotencyKey: "stage-fixture",
    });
    await result.current.liveRequest(items);
    expect(
      new Headers(fetcher.mock.calls[0][1].headers).get("idempotency-key"),
    ).toBe("stage-fixture");
    expect(
      new Headers(fetcher.mock.calls[1][1].headers).has("idempotency-key"),
    ).toBe(false);
    expect(
      fetcher.mock.calls.map((c) => new Headers(c[1].headers).get("x-tenant")),
    ).toEqual(["stage", "live"]);
  });
  it("tracks public health, retries and releases its interval", async () => {
    vi.useFakeTimers();
    const fetcher = vi
      .fn()
      .mockResolvedValueOnce(Response.json({ version: "0.6.1" }))
      .mockRejectedValueOnce(new Error("offline"))
      .mockResolvedValue(new Response("", { status: 503 }));
    vi.stubGlobal("fetch", fetcher);
    const { result, unmount } = renderHook(useServerHealth);
    await act(async () => {});
    expect(result.current).toEqual({
      serverReady: true,
      serverVersion: "0.6.1",
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(30000);
    });
    // The version stays readable while the server does not answer.
    expect(result.current).toEqual({
      serverReady: false,
      serverVersion: "0.6.1",
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(30000);
    });
    expect(result.current.serverReady).toBe(false);
    unmount();
    expect(vi.getTimerCount()).toBe(0);
  });
  it("states no version when the health answer has none", async () => {
    for (const body of ["{}", "null", "ready"]) {
      vi.stubGlobal(
        "fetch",
        vi.fn(async () => new Response(body)),
      );
      const { result, unmount } = renderHook(useServerHealth);
      await waitFor(() => expect(result.current.serverReady).toBe(true));
      expect(result.current.serverVersion).toBe("");
      unmount();
    }
  });
  it("ignores a late health reply after unmount", async () => {
    let reply!: (v: unknown) => void;
    vi.stubGlobal(
      "fetch",
      vi.fn(
        () =>
          new Promise((resolve) => {
            reply = resolve;
          }),
      ),
    );
    const { unmount } = renderHook(useServerHealth);
    unmount();
    await act(async () => reply(Response.json({ version: "0.6.1" })));
  });
  it("ignores a late failed health reply after unmount", async () => {
    let reject!: (v: unknown) => void;
    vi.stubGlobal(
      "fetch",
      vi.fn(
        () =>
          new Promise((_, r) => {
            reject = r;
          }),
      ),
    );
    const { unmount } = renderHook(useServerHealth);
    unmount();
    await act(async () => reject(new Error("offline")));
  });
  it("labels every built-in tab in all four languages", async () => {
    const { result } = renderHook(
      () => ({ ...useStudioNavigation(), ...useLocale() }),
      { wrapper: LocaleProvider },
    );
    for (const locale of Object.keys(locales) as (keyof typeof locales)[]) {
      act(() => result.current.setLocale(locale));
      await waitFor(() => expect(result.current.locale).toBe(locale));
      for (const tab of result.current.nav)
        expect(result.current.tabLabel(tab.id).trim()).not.toBe("");
    }
  });
  it.each([useStudio, useStorefront])(
    "rejects views outside their scoped controller",
    (hook) => {
      expect(() => renderHook(hook as () => unknown)).toThrow(
        /requires .*Context/,
      );
    },
  );
});

it("selects preview channel and content language without changing the authenticated tenant", async () => {
  const fetcher = vi
    .fn()
    .mockResolvedValue({ ok: true, json: async () => ({ data: {} }) });
  vi.stubGlobal("fetch", fetcher);
  await createStudioRequest("token-fixture", "private-stage", "en-GB")(
    "/store-api/company",
    undefined,
    "GET",
    { salesChannel: "france", locale: "fr-FR" },
  );
  expect(fetcher.mock.calls[0][1].headers).toMatchObject({
    Authorization: "Bearer token-fixture",
    "x-tenant": "private-stage",
    "sw-sales-channel-id": "france",
    "x-commerce-locale": "fr-FR",
  });
});
