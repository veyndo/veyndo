/** Protected deep links and in-place reauthentication preserve drafts and reject another identity. */
import {
  act,
  fireEvent,
  render,
  renderHook,
  screen,
  waitFor,
} from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { useStudioController } from "../../src/admin/shell/useStudioController";
import { LocaleProvider, LocaleScope } from "../../src/shared/i18n/i18n";
import { ownerRights, session, overview, providers } from "./fixtures";
import { reportMerchantSessionFailure } from "../../src/shared/api/merchant-session";
import PersonalAccountForm from "../../../components/identity/ui/admin/team/PersonalAccountForm";

it("enforces shop slugs with modern HTML Unicode-set pattern validation", () => {
  render(
    <PersonalAccountForm
      run={vi.fn()}
      mode="register"
      onSession={vi.fn()}
      s={(key) => key}
      busy={false}
    />,
  );
  const input = screen.getByLabelText("workspaceId") as HTMLInputElement;
  const pattern = new RegExp(`^(?:${input.pattern})$`, "v");
  for (const value of ["ab", "release-browser-shop", "shop2026"])
    expect(pattern.test(value)).toBe(true);
  for (const value of ["-shop", "Shop", "my_shop", "shop name", "shop/other"])
    expect(pattern.test(value)).toBe(false);
});
it.each(["register", "login", "join"] as const)(
  "says which language a new shop starts in and nothing the other forms refuse (%s)",
  async (mode) => {
    const sent = vi.fn(async (_path: RequestInfo | URL, _init?: RequestInit) =>
      Response.json(session),
    );
    vi.stubGlobal("fetch", sent);
    render(
      <LocaleScope locale="de-DE">
        <PersonalAccountForm
          run={(submit) => submit()}
          mode={mode}
          onSession={vi.fn()}
          s={(key) => key}
          busy={false}
        />
      </LocaleScope>,
    );
    for (const [label, value] of Object.entries({
      email: "owner@example.test",
      accountName: "Owner",
      password: "synthetic password",
      workspaceName: "Hofladen",
      workspaceId: "hofladen",
      invitationToken: "a".repeat(64),
    })) {
      const field = screen.queryByLabelText(label);
      if (field) fireEvent.change(field, { target: { value } });
    }
    fireEvent.click(screen.getByRole("button", { name: mode }));
    // The sign-in form asks a question of its own, without a body.
    const request = () => sent.mock.calls.find(([, init]) => init?.body);
    await waitFor(() => expect(request()).toBeDefined());
    const body = JSON.parse(String(request()?.[1]?.body));
    expect(body.locale).toBe(mode === "register" ? "de-DE" : undefined);
    expect(Object.keys(body).sort()).toEqual(
      {
        register: [
          "email",
          "locale",
          "name",
          "password",
          "workspaceId",
          "workspaceName",
        ],
        login: ["email", "password"],
        join: ["invitationToken", "name", "password"],
      }[mode],
    );
  },
);
function network() {
  const fetcher = vi.fn(async (path: RequestInfo | URL) => ({
    ok: true,
    status: 200,
    json: async (): Promise<unknown> =>
      String(path) === "/api/auth/session"
        ? session
        : String(path) === "/api/merchant/overview"
          ? overview
          : String(path) === "/api/agent/providers"
            ? providers
            : { permissions: ownerRights, environments: [], conversations: [] },
  }));
  vi.stubGlobal("fetch", fetcher);
  return fetcher;
}
function controller() {
  return renderHook(
    () => useStudioController({ onChanged: vi.fn(), onExit: vi.fn() }),
    { wrapper: LocaleProvider },
  );
}
it("waits for an incoming handoff before connecting an already signed-in browser", async () => {
  sessionStorage.setItem("rac-user-token", "preceding-session");
  history.replaceState(
    null,
    "",
    "/?shop=unit-shop&login_ticket=one-use#merchant",
  );
  let finish!: (value: unknown) => void;
  const redeemed = new Promise((resolve) => {
    finish = resolve;
  });
  const fetcher = network();
  const normal = fetcher.getMockImplementation()!;
  fetcher.mockImplementation(async (path) =>
    String(path) === "/api/auth/redeem"
      ? { ok: true, status: 200, json: async () => redeemed }
      : normal(path),
  );
  const { result } = controller();
  await waitFor(() =>
    expect(
      fetcher.mock.calls.some(([p]) => String(p) === "/api/auth/redeem"),
    ).toBe(true),
  );
  expect(result.current.auth.active).toBe(false);
  expect(
    fetcher.mock.calls.some(([p]) => String(p) === "/api/auth/access"),
  ).toBe(false);
  await act(async () => finish({ ...session, token: "accepted-handoff" }));
  await waitFor(() => expect(result.current.connected).toBe(true));
  expect(result.current.token).toBe("accepted-handoff");
  expect(location.search).not.toContain("login_ticket");
});
it("redirects anonymous deep links to login without requesting protected workspaces", async () => {
  history.replaceState(
    null,
    "",
    "/?shop=unit-shop&studio=productData&entity=lamp#merchant",
  );
  const fetcher = network();
  const { result } = controller();
  await waitFor(() => expect(location.hash).toBe("#login"));
  expect(result.current.auth.identity).toBeUndefined();
  expect(result.current.tab).toBe("productData");
  expect(new URLSearchParams(location.search).get("entity")).toBe("lamp");
  expect(fetcher.mock.calls.every(([p]) => String(p) === "/health")).toBe(true);
});
it("keeps the entity, draft and transport stable through same-user reauthentication", async () => {
  sessionStorage.setItem("rac-user-token", "access-test-token");
  network();
  const { result } = controller();
  await waitFor(() => expect(result.current.connected).toBe(true));
  act(() => {
    result.current.openEntity("productData", "lamp");
    result.current.setDraft("Unsaved text");
  });
  const before = result.current.request;
  act(() =>
    reportMerchantSessionFailure(
      "/api/merchant/products",
      { Authorization: "Bearer access-test-token" },
      401,
      "Session or integration key expired or invalid",
    ),
  );
  expect(result.current.sessionExpired).toBe(true);
  expect(result.current.connected).toBe(true);
  expect(result.current.data).toEqual(overview);
  expect(result.current.entityTarget?.id).toBe("lamp");
  expect(sessionStorage.getItem("rac-user-token")).toBeNull();
  await act(() =>
    result.current.auth.accept({ ...session, token: "access-renewed" }),
  );
  await waitFor(() => expect(result.current.sessionExpired).toBe(false));
  expect(result.current.request).toBe(before);
  expect(result.current.entityTarget?.id).toBe("lamp");
  expect(result.current.draft).toBe("Unsaved text");
  expect(location.hash).toBe("#merchant");
});
it("does not resume a private editor with a different account or missing shop membership", async () => {
  sessionStorage.setItem("rac-user-token", "access-test-other");
  network();
  const { result } = controller();
  await waitFor(() => expect(result.current.connected).toBe(true));
  await expect(
    result.current.auth.accept({
      ...session,
      token: "foreign",
      user: { ...session.user, id: "another" },
    }),
  ).rejects.toThrow();
  await expect(
    result.current.auth.accept({
      ...session,
      token: "foreign",
      workspaces: [],
    }),
  ).rejects.toThrow();
  expect(result.current.token).toBe("access-test-other");
});

it("rejects an expired stored token before loading any protected data", async () => {
  sessionStorage.setItem("rac-user-token", "access-initial-expired");
  const fetcher = vi.fn(async (p: RequestInfo | URL) =>
    String(p) === "/health"
      ? { ok: true }
      : {
          ok: false,
          status: 401,
          json: async () => ({
            errors: [
              { detail: "Session or integration key expired or invalid" },
            ],
          }),
        },
  );
  vi.stubGlobal("fetch", fetcher);
  const { result } = controller();
  await waitFor(() => expect(location.hash).toBe("#login"));
  expect(result.current.auth.identity).toBeUndefined();
  expect(result.current.sessionExpired).toBe(false);
  expect(
    fetcher.mock.calls.every(([p]) =>
      ["/health", "/api/auth/session"].includes(String(p)),
    ),
  ).toBe(true);
});
it("pauses later writes and resumes with fresh credentials without replaying the failed operation", async () => {
  sessionStorage.setItem("rac-user-token", "access-paused");
  const fetcher = network();
  const { result } = controller();
  await waitFor(() => expect(result.current.connected).toBe(true));
  act(() =>
    reportMerchantSessionFailure(
      "/api/merchant/products",
      { Authorization: "Bearer access-paused" },
      401,
      "Session or integration key expired or invalid",
    ),
  );
  const count = fetcher.mock.calls.length;
  await expect(
    result.current.request("/api/merchant/products/lamp", { price: 42 }, "PUT"),
  ).rejects.toMatchObject({ status: 401 });
  expect(fetcher.mock.calls.length).toBe(count);
  await act(() =>
    result.current.auth.accept({ ...session, token: "access-write-renewed" }),
  );
  expect(
    fetcher.mock.calls.filter(([p]) => String(p).endsWith("products/lamp")),
  ).toHaveLength(0);
});

it("explicitly resumes the same browser account without losing the current draft", async () => {
  sessionStorage.setItem("rac-user-token", "resume-browser-start");
  const fetcher = network();
  const { result } = controller();
  await waitFor(() => expect(result.current.connected).toBe(true));
  act(() => {
    result.current.setDraft("Keep my unsaved draft");
    result.current.openEntity("productData", "lamp");
  });
  act(() =>
    reportMerchantSessionFailure(
      "/api/merchant/products",
      { Authorization: "Bearer resume-browser-start" },
      401,
      "Browser session changed or CSRF proof is invalid",
    ),
  );
  document.cookie = `veyndo-csrf=${"e".repeat(64)}; Path=/`;
  fetcher.mockImplementation(async (path: RequestInfo | URL) => ({
    ok: true,
    status: 200,
    json: async () =>
      String(path) === "/api/auth/session"
        ? { ...session, token: "browser-session" }
        : { permissions: ownerRights },
  }));
  await act(() => result.current.auth.resume());
  expect(result.current.sessionExpired).toBe(false);
  expect(result.current.token).toBe("browser-session");
  expect(result.current.draft).toBe("Keep my unsaved draft");
  expect(result.current.entityTarget?.id).toBe("lamp");
  expect(
    fetcher.mock.calls.some(([path]) => String(path).endsWith("products/lamp")),
  ).toBe(false);
});
