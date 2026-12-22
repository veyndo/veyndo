/** Actual consent and checkout components with synthetic transport; no external provider calls. */
import {
  act,
  fireEvent,
  render,
  renderHook,
  screen,
  waitFor,
} from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import PrivacyProvider from "../../../components/shop/ui/storefront/legal/PrivacyProvider";
import CheckoutLegal from "../../../components/shop/ui/storefront/legal/CheckoutLegal";
import ConfirmErasure from "../../../components/shop/ui/storefront/legal/ConfirmErasure";
import ConsumerRequestForm from "../../../components/shop/ui/storefront/legal/ConsumerRequestForm";
import ExternalVideo from "../../src/shared/legal/ExternalVideo";
import {
  consentChoice,
  consentCurrent,
  openConsent,
  publishConsent,
  usePurpose,
} from "../../src/shared/legal/consent-store";
import {
  defaultLegal,
  type LegalPolicy,
} from "../../src/shared/legal/legal-types";
const reply = (value: unknown) => ({
  ok: true,
  status: 200,
  json: async () => value,
});
function transport(strictCheckout = false) {
  const p: LegalPolicy = {
    data: { ...defaultLegal(), strictCheckout },
    policyVersion: "v1",
    mainLocale: "en-GB",
    locales: ["en-GB"],
    salesChannelId: "default",
  };
  const fetcher = vi.fn(async (url: string, init: RequestInit) => {
    if (url === "/store-api/legal") return reply(p);
    if (init.method === "PUT")
      return reply({
        ...JSON.parse(init.body as string),
        decided: true,
        expiresAt: "2099-01-01T00:00:00Z",
      });
    return reply({ choices: {}, decided: false, policyVersion: "v1" });
  });
  vi.stubGlobal("fetch", fetcher);
  return fetcher;
}
function view(children?: React.ReactNode) {
  return render(
    <LocaleProvider>
      <PrivacyProvider token="fixture">{children}</PrivacyProvider>
    </LocaleProvider>,
  );
}
describe("Consent", () => {
  it("denies by default and isolates policies, expiry, tenants and channels", () => {
    const c = {
      choices: { analytics: true },
      decided: true,
      policyVersion: "v1",
      expiresAt: "2099-01-01",
    };
    expect(consentChoice().decided).toBe(false);
    expect(consentCurrent(c, "v2")).toBe(false);
    expect(consentCurrent({ ...c, expiresAt: "2000-01-01" }, "v1")).toBe(false);
    expect(consentCurrent(c, "v1")).toBe(true);
    publishConsent(c);
    history.replaceState(null, "", "/?shop=other&channel=retail");
    expect(consentChoice().decided).toBe(false);
  });
  it("expires a granted purpose at the exact receipt deadline", () => {
    vi.useFakeTimers();
    try {
      const hook = renderHook(() => usePurpose("analytics"));
      act(() =>
        publishConsent({
          choices: { analytics: true },
          decided: true,
          policyVersion: "v1",
          expiresAt: new Date(Date.now() + 1000).toISOString(),
        }),
      );
      expect(hook.result.current).toBe(true);
      act(() => vi.advanceTimersByTime(1000));
      expect(hook.result.current).toBe(false);
    } finally {
      vi.useRealTimers();
    }
  });
  it("persists explicit acceptance and withdraws through the same dialog", async () => {
    const fetcher = transport();
    view();
    const hook = renderHook(() => usePurpose("analytics"));
    await screen.findByRole("button", { name: "Reject optional" });
    expect(hook.result.current).toBe(false);
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "Accept optional" })),
    );
    await waitFor(() => expect(hook.result.current).toBe(true));
    act(() => openConsent());
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "Reject optional" })),
    );
    expect(hook.result.current).toBe(false);
    expect(
      JSON.parse(fetcher.mock.calls.at(-1)![1].body as string).choices,
    ).toEqual({});
  });
  it("ignores legacy grants, preserves unfinished choices and denies failed saves", async () => {
    localStorage.setItem("rac-analytics:unit-shop:default", "granted");
    const fetcher = transport();
    view();
    await screen.findByRole("button", { name: "Choose individually" });
    fireEvent.click(
      screen.getByRole("button", { name: "Choose individually" }),
    );
    expect(
      screen
        .getAllByRole("checkbox")
        .every((e) => !(e as HTMLInputElement).checked),
    ).toBe(true);
    const check = screen.getByRole("checkbox", { name: "Shop analytics" });
    fireEvent.click(check);
    await act(async () => window.dispatchEvent(new Event("focus")));
    expect(check).toBeChecked();
    fetcher.mockRejectedValueOnce(new Error("Unavailable"));
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "Accept optional" })),
    );
    expect(consentChoice().decided).toBe(false);
    expect(screen.getByRole("alert")).toHaveTextContent("Unavailable");
  });
  it("mounts remote video only with permission and removes it on revocation", () => {
    const { container } = render(
      <LocaleProvider>
        <ExternalVideo url="https://video.example.test/p.mp4" />
      </LocaleProvider>,
    );
    expect(container.querySelector("video")).toBeNull();
    act(() =>
      publishConsent({
        choices: { externalMedia: true },
        decided: true,
        policyVersion: "v1",
      }),
    );
    expect(container.querySelector("video")?.src).toBe(
      "https://video.example.test/p.mp4",
    );
    act(() => publishConsent());
    expect(container.querySelector("video")).toBeNull();
  });
});
describe("Checkout and declarations", () => {
  it("requires separate digital approval and persists exactly at purchase", async () => {
    const fetcher = transport(true),
      ready = vi.fn();
    view(<CheckoutLegal token="fixture" digital onReady={ready} />);
    await screen.findByRole("button", { name: "Reject optional" });
    const checks = screen.getAllByRole("checkbox");
    fireEvent.click(checks[0]);
    expect(ready.mock.calls.at(-1)![0]).toBe(false);
    fireEvent.click(checks[1]);
    expect(ready.mock.calls.at(-1)![0]).toBe(true);
    expect(
      fetcher.mock.calls.filter(([, init]) => init.method === "PUT"),
    ).toHaveLength(0);
    await ready.mock.calls.at(-1)![1]();
    expect(
      fetcher.mock.calls.filter(([, init]) => init.method === "PUT"),
    ).toHaveLength(1);
  });
  it("does not request a digital waiver for physical products", async () => {
    transport(true);
    view(<CheckoutLegal token="fixture" digital={false} onReady={vi.fn()} />);
    await screen.findByRole("button", { name: "Reject optional" });
    expect(screen.getAllByRole("checkbox")).toHaveLength(1);
  });
  it("collects a declaration in two steps without refunding or deleting", async () => {
    const fetcher = vi.fn().mockResolvedValue(
      reply({
        id: "receipt",
        data: { receivedAt: "2026-10-06", reference: "V-1" },
      }),
    );
    vi.stubGlobal("fetch", fetcher);
    render(
      <LocaleProvider>
        <ConsumerRequestForm token="fixture" withdrawal />
      </LocaleProvider>,
    );
    const form = screen.getByRole("button").closest("form")!;
    fireEvent.submit(form);
    expect(fetcher).not.toHaveBeenCalled();
    fireEvent.submit(form);
    await waitFor(() =>
      expect(screen.getByRole("link")).toHaveAttribute(
        "download",
        "veyndo-receipt.txt",
      ),
    );
    expect(fetcher).toHaveBeenCalledOnce();
    expect(JSON.parse(fetcher.mock.calls[0][1].body).kind).toBe("withdrawal");
  });
});

describe("The link in the mail about an erasure", () => {
  const link = "#privacy-erase/request-1/secret-1".slice(1);
  function answering(status: number, value: unknown) {
    const fetcher = vi.fn(async (_url: string, _init: RequestInit) => ({
      ok: status === 200,
      status,
      json: async () => value,
    }));
    vi.stubGlobal("fetch", fetcher);
    render(
      <LocaleProvider>
        <ConfirmErasure path={link} />
      </LocaleProvider>,
    );
    return fetcher;
  }

  it("erases after a click only and says that an account with the address remains", async () => {
    const fetcher = answering(200, { erased: true, accountRemains: true });
    expect(screen.getByText(/This cannot be undone/)).toBeInTheDocument();
    expect(fetcher).not.toHaveBeenCalled();
    fireEvent.click(
      screen.getByRole("button", { name: "Erase my guest data" }),
    );
    expect(
      await screen.findByText("Your guest data is erased."),
    ).toBeInTheDocument();
    expect(screen.getByText(/A customer account/)).toBeInTheDocument();
    const [url, init] = fetcher.mock.calls[0];
    expect(url).toBe("/store-api/account/erasure");
    expect(JSON.parse(init.body as string)).toEqual({
      request: "request-1",
      confirmation: "secret-1",
    });
  });

  it.each(["en-GB", "de-DE", "fr-FR", "es-ES"])(
    "says in %s that a used or old link needs a new request",
    async (locale) => {
      localStorage.setItem("rac-locale", locale);
      try {
        const detail = "This confirmation link was used already or has expired";
        answering(404, { errors: [{ detail }] });
        fireEvent.click(screen.getByRole("button"));
        const alert = await screen.findByRole("alert");
        expect(alert.textContent).not.toBe(detail);
        expect(alert.textContent).toMatch(/seven|sieben|sept|siete/);
      } finally {
        localStorage.removeItem("rac-locale");
      }
    },
  );
});

it("keeps a confirmed server decision when browser storage is unavailable", async () => {
  transport();
  view();
  await screen.findByRole("button", { name: "Reject optional" });
  const storage = vi
    .spyOn(Storage.prototype, "setItem")
    .mockImplementation(() => {
      throw new Error("storage disabled");
    });
  try {
    fireEvent.click(screen.getByRole("button", { name: "Accept optional" }));
    await waitFor(() => expect(consentChoice().choices.analytics).toBe(true));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  } finally {
    storage.mockRestore();
  }
});
it("a late save for the previous cart cannot grant consent to the next cart", async () => {
  const fetcher = transport();
  let finish!: (v: any) => void;
  const original = fetcher.getMockImplementation()!;
  fetcher.mockImplementation((url, init) =>
    init.method === "PUT"
      ? new Promise((resolve) => {
          finish = resolve;
        })
      : original(url, init),
  );
  const tree = (token: string) => (
    <LocaleProvider>
      <PrivacyProvider token={token}>{null}</PrivacyProvider>
    </LocaleProvider>
  );
  const rendered = render(tree("first"));
  await screen.findByRole("button", { name: "Accept optional" });
  fireEvent.click(screen.getByRole("button", { name: "Accept optional" }));
  rendered.rerender(tree("second"));
  await screen.findByRole("button", { name: "Reject optional" });
  await act(async () =>
    finish(
      reply({
        choices: { analytics: true },
        decided: true,
        policyVersion: "v1",
        expiresAt: "2099-01-01",
      }),
    ),
  );
  expect(consentChoice().decided).toBe(false);
  expect(screen.getByRole("button", { name: "Accept optional" })).toBeEnabled();
});
it("an older refresh cannot undo a newly saved decision", async () => {
  const fetcher = transport();
  view();
  await screen.findByRole("button", { name: "Accept optional" });
  let finish!: (v: any) => void;
  const original = fetcher.getMockImplementation()!;
  fetcher.mockImplementation((url, init) =>
    url === "/store-api/privacy/consent" && init.method !== "PUT"
      ? new Promise((resolve) => {
          finish = resolve;
        })
      : original(url, init),
  );
  await act(async () => window.dispatchEvent(new Event("focus")));
  fireEvent.click(screen.getByRole("button", { name: "Accept optional" }));
  await waitFor(() => expect(consentChoice().choices.analytics).toBe(true));
  await act(async () =>
    finish(reply({ choices: {}, decided: false, policyVersion: "v1" })),
  );
  expect(consentChoice().choices.analytics).toBe(true);
  expect(screen.queryByRole("dialog")).toBeNull();
});
