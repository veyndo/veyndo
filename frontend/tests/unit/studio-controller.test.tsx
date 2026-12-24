/** Controller regressions exercise real state transitions, failures and environment routing. */
import { act, renderHook, waitFor } from "@testing-library/react";
import { it, expect, vi } from "vitest";
import { useStudioController } from "../../src/admin/shell/useStudioController";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import { ownerRights, overview, providers, session } from "./fixtures";
import type { Message } from "../../src/admin/shell/studio-types";
import { shopApi } from "../../src/shared/api/shop-api";
function network(
  applyResult: { applied: boolean; queued?: boolean } = { applied: true },
) {
  const messages: Message[] = [
    {
      id: 1,
      role: "assistant",
      content: "Fixture answer",
      applied: false,
      data: { taskId: "unit-task" },
    },
  ];
  const fetcher = vi.fn(
    async (path: RequestInfo | URL, options?: RequestInit) => {
      const p = String(path);
      let value: unknown;
      if (p === "/health") return { ok: true };
      if (p === "/api/auth/access") value = { permissions: ownerRights };
      else if (p === "/api/environments")
        value = { environments: [{ id: "stage", name: "Stage" }] };
      else if (p === "/api/agent/providers") value = providers;
      else if (p === "/api/merchant/overview") value = overview;
      else if (p === "/api/agent/conversations")
        value = { conversations: [{ id: "c", title: "Fixture conversation" }] };
      else if (p === "/api/auth/session") value = session;
      else if (p === "/api/agent/conversations/c" || p === "/api/agent/chat")
        value = {
          conversationId: "c",
          messages,
          run: { taskId: "unit-task", state: "ready", revision: 5 },
        };
      else if (p === "/api/agent/tasks/unit-task/apply") value = applyResult;
      else throw Error("Unexpected fixture path " + p + " " + options?.method);
      return { ok: true, json: async () => value };
    },
  );
  vi.stubGlobal("fetch", fetcher);
  return { fetcher, messages };
}
it("does not authenticate a signed-out user merely because the server is healthy", async () => {
  network();
  const { result } = renderHook(
    () => useStudioController({ onChanged: vi.fn(), onExit: vi.fn() }),
    { wrapper: LocaleProvider },
  );
  await waitFor(() => expect(result.current.serverReady).toBe(true));
  expect(result.current.connected).toBe(false);
  act(() => result.current.setDraft("hello"));
  await act(() => result.current.send());
  expect(result.current.messages).toEqual([]);
});
it("loads a scoped session, preserves staging headers, sends and applies a plan", async () => {
  sessionStorage.setItem("rac-user-token", "unit-token");
  const { fetcher, messages } = network();
  const changed = vi.fn();
  const { result } = renderHook(
    () => useStudioController({ onChanged: changed, onExit: vi.fn() }),
    { wrapper: LocaleProvider },
  );
  await waitFor(() => expect(result.current.connected).toBe(true));
  expect(result.current.workspaceName).toBe("Unit shop");
  expect(result.current.role).toBe("owner");
  act(() => result.current.intent("Question"));
  expect(result.current.draft).toBe("Question");
  await act(() => result.current.send());
  expect(result.current.messages).toEqual(messages);
  expect(result.current.pendingText).toBe("");
  expect(result.current.id).toBe("c");
  await act(() => result.current.apply(messages[0]));
  expect(changed).toHaveBeenCalledTimes(1);
  expect(result.current.notice?.key).toBe("approvedAction");
  act(() => result.current.newChat());
  expect(result.current.messages).toEqual([]);
  expect(result.current.id).toBeUndefined();
  act(() => result.current.setEnvironment("stage"));
  await waitFor(() => expect(result.current.connected).toBe(true));
  await act(() => result.current.request("/api/merchant/overview"));
  const call = fetcher.mock.calls.at(-1)!;
  expect(Object.fromEntries(new Headers(call[1]?.headers))).toMatchObject({
    "x-tenant": "stage",
    authorization: "Bearer unit-token",
  });
  await act(() => result.current.refreshEnvironments());
  expect(result.current.environments[0].id).toBe("stage");
  act(() => result.current.setTheme("dark"));
  expect(localStorage.getItem("rac-studio-theme-v03")).toBe("dark");
});
it("restores a failed chat draft and clears the pending indicator", async () => {
  sessionStorage.setItem("rac-user-token", "unit-token");
  const { fetcher } = network();
  const { result } = renderHook(
    () => useStudioController({ onChanged: vi.fn(), onExit: vi.fn() }),
    { wrapper: LocaleProvider },
  );
  await waitFor(() => expect(result.current.connected).toBe(true));
  fetcher.mockImplementationOnce(async () => {
    throw Error("Offline");
  });
  act(() => result.current.setDraft("Keep this"));
  await act(() => result.current.send());
  expect(result.current.draft).toBe("Keep this");
  expect(result.current.busy).toBe(false);
  expect(result.current.error).toBe("Offline");
  expect(result.current.pendingText).toBe("");
  await act(() =>
    result.current.run(async () => {
      throw "String failure";
    }),
  );
  expect(result.current.error).toBe("String failure");
});
it("does not install a late session after unmount", async () => {
  sessionStorage.setItem("rac-user-token", "unit-token");
  const pending: ((v: unknown) => void)[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(() => new Promise((resolve) => pending.push(resolve))),
  );
  const { unmount } = renderHook(
    () => useStudioController({ onChanged: vi.fn(), onExit: vi.fn() }),
    { wrapper: LocaleProvider },
  );
  unmount();
  await act(async () =>
    pending.forEach((resolve) => resolve({ ok: true, json: async () => ({}) })),
  );
});
it("keeps loading distinct from sign-out when switching to a slow staging environment", async () => {
  sessionStorage.setItem("rac-user-token", "unit-token");
  const { fetcher } = network();
  const { result } = renderHook(
    () => useStudioController({ onChanged: vi.fn(), onExit: vi.fn() }),
    { wrapper: LocaleProvider },
  );
  await waitFor(() => expect(result.current.connected).toBe(true));
  const original = fetcher.getMockImplementation()!;
  let finish!: () => void;
  fetcher.mockImplementation((path, options) =>
    String(path) === "/api/merchant/overview" &&
    new Headers(options?.headers).get("x-tenant") === "stage"
      ? new Promise((resolve) => {
          finish = () => resolve({ ok: true, json: async () => overview });
        })
      : original(path, options),
  );
  act(() => result.current.setEnvironment("stage"));
  await waitFor(() => expect(finish).toBeDefined());
  expect(result.current.connected).toBe(false);
  expect(result.current.connectionPending).toBe(true);
  expect(result.current.auth.active).toBe(true);
  expect(result.current.sessionExpired).toBe(false);
  await act(async () => finish());
  await waitFor(() => expect(result.current.connected).toBe(true));
  expect(result.current.connectionPending).toBe(false);
});
it("keeps an authenticated editor mounted while changing UI language and disconnects if revalidation fails", async () => {
  sessionStorage.setItem("rac-user-token", "unit-token");
  const { fetcher } = network();
  const { result } = renderHook(
    () => useStudioController({ onChanged: vi.fn(), onExit: vi.fn() }),
    { wrapper: LocaleProvider },
  );
  await waitFor(() => expect(result.current.connected).toBe(true));
  const original = fetcher.getMockImplementation()!;
  let reject!: (error: Error) => void;
  fetcher.mockImplementation((path, options) =>
    String(path) === "/api/auth/session"
      ? new Promise((_resolve, fail) => {
          reject = fail;
        })
      : original(path, options),
  );
  act(() => result.current.setLocale("de-DE"));
  await waitFor(() => expect(reject).toBeDefined());
  expect(result.current.connected).toBe(true);
  await act(async () => reject(new Error("Session expired")));
  expect(result.current.connected).toBe(false);
  expect(result.current.data).toBeUndefined();
});

it("suspends Studio in place when a product request rejects the current session", async () => {
  sessionStorage.setItem("rac-user-token", "unit-token");
  const { fetcher, messages } = network();
  const { result } = renderHook(
    () => useStudioController({ onChanged: vi.fn(), onExit: vi.fn() }),
    { wrapper: LocaleProvider },
  );
  await waitFor(() => expect(result.current.connected).toBe(true));
  act(() => result.current.setMessages(messages));
  const original = fetcher.getMockImplementation()!;
  fetcher.mockImplementation((path, options) =>
    String(path).startsWith("/api/merchant/products")
      ? Promise.resolve({
          ok: false,
          status: 401,
          json: async () => ({
            errors: [
              { detail: "Session or integration key expired or invalid" },
            ],
          }),
        })
      : original(path, options),
  );
  await act(async () => {
    await expect(
      result.current.request("/api/merchant/products?limit=25"),
    ).rejects.toMatchObject({ status: 401 });
  });
  expect(result.current.connected).toBe(true);
  expect(result.current.sessionExpired).toBe(true);
  expect(result.current.token).toBe("unit-token");
  expect(sessionStorage.getItem("rac-user-token")).toBeNull();
  expect(result.current.data).toEqual(overview);
  expect(result.current.access).toEqual(ownerRights);
  expect(result.current.messages).toEqual(messages);
  expect(result.current.auth.active).toBe(false);
  sessionStorage.setItem("rac-user-token", "renewed-token");
  act(() => result.current.setToken("renewed-token"));
  await waitFor(() => expect(result.current.connected).toBe(true));
  expect(result.current.data).toEqual(overview);
});

it("also expires shared merchant requests and revalidates on returning to Studio", async () => {
  sessionStorage.setItem("rac-user-token", "unit-token");
  const { fetcher } = network();
  const { result } = renderHook(
    () => useStudioController({ onChanged: vi.fn(), onExit: vi.fn() }),
    { wrapper: LocaleProvider },
  );
  await waitFor(() => expect(result.current.connected).toBe(true));
  const original = fetcher.getMockImplementation()!;
  fetcher.mockImplementation((path, options) =>
    String(path) === "/api/auth/session"
      ? Promise.resolve({
          ok: false,
          status: 401,
          json: async () => ({
            errors: [
              { detail: "Session or integration key expired or invalid" },
            ],
          }),
        })
      : original(path, options),
  );
  await act(async () => window.dispatchEvent(new Event("focus")));
  await waitFor(() => expect(result.current.sessionExpired).toBe(true));
  expect(result.current.data).toEqual(overview);
  fetcher.mockImplementation(original);
  sessionStorage.setItem("rac-user-token", "renewed-token");
  act(() => result.current.setToken("renewed-token"));
  await waitFor(() => expect(result.current.connected).toBe(true));
  fetcher.mockImplementationOnce(async () => ({
    ok: false,
    status: 401,
    json: async () => ({
      errors: [{ detail: "Session or integration key expired or invalid" }],
    }),
  }));
  await act(async () => {
    await expect(
      shopApi(
        "/api/workspace/members",
        undefined,
        undefined,
        undefined,
        "renewed-token",
      ),
    ).rejects.toMatchObject({ status: 401 });
  });
  expect(result.current.sessionExpired).toBe(true);
});

it.each([
  ["developers", "developers"],
  ["unknown", "workspace"],
])(
  "opens only a known Studio workspace from the %s deep link",
  async (target, expected) => {
    history.replaceState(
      null,
      "",
      `/?shop=unit-shop&studio=${target}#merchant`,
    );
    network();
    const { result } = renderHook(
      () => useStudioController({ onChanged: vi.fn(), onExit: vi.fn() }),
      { wrapper: LocaleProvider },
    );
    expect(result.current.tab).toBe(expected);
    await waitFor(() => expect(result.current.serverReady).toBe(true));
  },
);

it("refreshes the shared app registry only after a successful workspace refresh", async () => {
  sessionStorage.setItem("rac-user-token", "unit-token");
  const { fetcher } = network(),
    changed = vi.fn();
  window.addEventListener("commerce.apps.changed", changed);
  try {
    const { result } = renderHook(
      () => useStudioController({ onChanged: vi.fn(), onExit: vi.fn() }),
      { wrapper: LocaleProvider },
    );
    await waitFor(() => expect(result.current.connected).toBe(true));
    await act(() => result.current.refresh());
    expect(changed).toHaveBeenCalledTimes(1);
    changed.mockClear();
    fetcher.mockRejectedValueOnce(Error("Workspace unavailable"));
    await act(async () => {
      await expect(result.current.refresh()).rejects.toThrow(
        "Workspace unavailable",
      );
    });
    expect(changed).not.toHaveBeenCalled();
  } finally {
    window.removeEventListener("commerce.apps.changed", changed);
  }
});
it("never presents a failed or connected workspace before checking the current shop and sandbox scope", async () => {
  sessionStorage.setItem("rac-user-token", "unit-token");
  const { fetcher } = network();
  const observations: {
    active: boolean;
    connected: boolean;
    pending: boolean;
  }[] = [];
  const { result } = renderHook(
    () => {
      const state = useStudioController({
        onChanged: vi.fn(),
        onExit: vi.fn(),
      });
      observations.push({
        active: state.auth.active,
        connected: state.connected,
        pending: state.connectionPending,
      });
      return state;
    },
    { wrapper: LocaleProvider },
  );
  await waitFor(() => expect(result.current.connected).toBe(true));
  expect(observations.some((s) => s.active && !s.connected && !s.pending)).toBe(
    false,
  );
  // A new sandbox must not display the preceding shop scope's connected workspace.
  fetcher.mockImplementation(async () => new Promise<never>(() => {}));
  act(() => result.current.setEnvironment("stage"));
  expect(result.current.connected).toBe(false);
  expect(result.current.connectionPending || result.current.auth.checking).toBe(
    true,
  );
});

it("keeps a private design handoff through route remounts, scoped to the current account and live shop", async () => {
  sessionStorage.setItem("rac-user-token", "unit-token");
  network();
  const { result } = renderHook(
    () => useStudioController({ onChanged: vi.fn(), onExit: vi.fn() }),
    { wrapper: LocaleProvider },
  );
  await waitFor(() =>
    expect({
      connected: result.current.connected,
      error: result.current.error,
    }).toEqual({ connected: true, error: "" }),
  );
  const reference = {
    workspace: result.current.workspace,
    environment: "stage",
    url: "https://source.example",
  };
  act(() => result.current.setDesignReference(reference));
  const proposal = {
    workspace: result.current.workspace,
    environment: "stage",
    region: "hero",
    instruction: "Tighten hero spacing",
    activeDigest: "art-99",
  };
  act(() => result.current.setDesignProposal(proposal));
  act(() => {
    result.current.setEnvironment("stage");
    result.current.selectTab("design");
  });
  await waitFor(() => {
    expect(result.current.designReference).toEqual(reference);
    expect(result.current.designProposal).toEqual(proposal);
  });
  act(() => result.current.setToken("other-account-token"));
  expect(result.current.designReference).toBeUndefined();
  expect(result.current.designProposal).toBeUndefined();
});

it("moves a live-shop proposal into the sandbox opened for it, never another account's or another sandbox's", async () => {
  sessionStorage.setItem("rac-user-token", "unit-token");
  network();
  const { result } = renderHook(
    () => useStudioController({ onChanged: vi.fn(), onExit: vi.fn() }),
    { wrapper: LocaleProvider },
  );
  await waitFor(() => expect(result.current.connected).toBe(true));
  const proposal = {
    workspace: result.current.workspace,
    environment: undefined,
    region: "headline",
    instruction: "Tighten hero spacing",
    activeDigest: "art-99",
  };
  act(() => result.current.setDesignProposal(proposal));
  act(() => {
    result.current.rebindProposal("stage");
    result.current.setEnvironment("stage");
  });
  expect(result.current.designProposal).toEqual({
    ...proposal,
    environment: "stage",
    fromLive: true,
  });
  // A proposal that already belongs to a sandbox stays there.
  act(() => result.current.rebindProposal("other-stage"));
  expect(result.current.designProposal?.environment).toBe("stage");
  // Another account cannot pull the pending proposal into its own sandbox.
  act(() => result.current.setDesignProposal(proposal));
  act(() => result.current.setToken("other-account-token"));
  act(() => result.current.rebindProposal("foreign-stage"));
  expect(result.current.designProposal).toBeUndefined();
});

it.each([
  [{ applied: false, queued: true }, "acceptedWork"],
  [{ applied: false }, undefined],
] as const)(
  "does not report queued or unconfirmed work as applied: %j",
  async (reply, key) => {
    sessionStorage.setItem("rac-user-token", "unit-token");
    const { messages } = network(reply);
    const { result } = renderHook(
      () => useStudioController({ onChanged: vi.fn(), onExit: vi.fn() }),
      { wrapper: LocaleProvider },
    );
    await waitFor(() => expect(result.current.connected).toBe(true));
    await act(() => result.current.apply(messages[0]));
    expect(result.current.notice?.key).toBe(key);
  },
);
it("does not show a late approval or reopen the old conversation after a new chat", async () => {
  sessionStorage.setItem("rac-user-token", "unit-token");
  const { fetcher, messages } = network();
  const changed = vi.fn();
  const { result } = renderHook(
    () => useStudioController({ onChanged: changed, onExit: vi.fn() }),
    { wrapper: LocaleProvider },
  );
  await waitFor(() => expect(result.current.connected).toBe(true));
  await act(() => result.current.load("c"));
  let complete!: (value: unknown) => void;
  const pending = new Promise((resolve) => {
    complete = resolve;
  });
  fetcher.mockImplementationOnce(async () => ({
    ok: true,
    json: () => pending,
  }));
  let applied!: Promise<void>;
  act(() => {
    applied = result.current.apply(messages[0]);
  });
  act(() => result.current.newChat());
  await act(async () => {
    complete({ applied: false, queued: true });
    await applied;
  });
  expect(result.current.id).toBeUndefined();
  expect(result.current.messages).toEqual([]);
  expect(result.current.notice).toBeUndefined();
  expect(changed).not.toHaveBeenCalled();
});

it.each(["conversation", "refresh"])(
  "keeps a new chat intact when approval is waiting for %s",
  async (boundary) => {
    sessionStorage.setItem("rac-user-token", "unit-token");
    const { fetcher, messages } = network();
    let complete!: () => void;
    const wait = new Promise<void>((resolve) => {
      complete = resolve;
    });
    const changed = vi.fn(() =>
      boundary === "refresh" ? wait : Promise.resolve(),
    );
    const { result } = renderHook(
      () => useStudioController({ onChanged: changed, onExit: vi.fn() }),
      { wrapper: LocaleProvider },
    );
    await waitFor(() => expect(result.current.connected).toBe(true));
    await act(() => result.current.load("c"));
    const original = fetcher.getMockImplementation()!;
    let waiting = false;
    if (boundary === "conversation")
      fetcher.mockImplementation(async (path, options) => {
        if (String(path) === "/api/agent/conversations/c") {
          waiting = true;
          await wait;
        }
        return original(path, options);
      });
    let applied!: Promise<void>;
    act(() => {
      applied = result.current.apply(messages[0]);
    });
    await waitFor(() =>
      expect(
        boundary === "conversation" ? waiting : changed.mock.calls.length > 0,
      ).toBe(true),
    );
    act(() => result.current.newChat());
    await act(async () => {
      complete();
      await applied;
    });
    expect(result.current.id).toBeUndefined();
    expect(result.current.messages).toEqual([]);
    expect(result.current.notice).toBeUndefined();
    if (boundary === "conversation") expect(changed).not.toHaveBeenCalled();
  },
);
it("restores the chosen sandbox after reload and keeps denied sandbox access closed", async () => {
  sessionStorage.setItem("rac-user-token", "unit-token");
  const { fetcher } = network();
  const mount = () =>
    renderHook(
      () => useStudioController({ onChanged: vi.fn(), onExit: vi.fn() }),
      { wrapper: LocaleProvider },
    );
  const first = mount();
  await waitFor(() => expect(first.result.current.connected).toBe(true));
  act(() => first.result.current.setEnvironment("stage"));
  await waitFor(() => expect(first.result.current.connected).toBe(true));
  first.unmount();
  fetcher.mockClear();
  sessionStorage.setItem("rac-user-token", "unit-token");
  const second = mount();
  await waitFor(() => expect(second.result.current.connected).toBe(true));
  expect(second.result.current.environment).toBe("stage");
  const accesses = fetcher.mock.calls.filter(
    ([path]) => path === "/api/auth/access",
  );
  expect(accesses.length).toBeGreaterThan(0);
  expect(
    accesses.every(
      ([, options]) =>
        new Headers(options?.headers).get("x-tenant") === "stage",
    ),
  ).toBe(true);
  second.unmount();
  const original = fetcher.getMockImplementation()!;
  fetcher.mockImplementation((path, options) =>
    path === "/api/auth/access"
      ? Promise.reject(new Error("Sandbox access revoked"))
      : original(path, options),
  );
  sessionStorage.setItem("rac-user-token", "unit-token");
  const denied = mount();
  await waitFor(() =>
    expect(denied.result.current.error).toContain("Sandbox access revoked"),
  );
  expect(denied.result.current.environment).toBe("stage");
  expect(denied.result.current.connected).toBe(false);
  fetcher.mockImplementation(original);
  act(() => denied.result.current.setEnvironment(""));
  await waitFor(() => expect(denied.result.current.connected).toBe(true));
  expect(denied.result.current.environment).toBe("");
});
