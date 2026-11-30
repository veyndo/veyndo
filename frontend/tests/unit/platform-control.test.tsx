/** Write-only keys, revision-guarded saves and explicit reversible trash confirmation. */
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import PlatformAI from "../../src/platform/PlatformAI";
import PlatformShopDetail from "../../src/platform/PlatformShopDetail";
import AdminHub from "../../src/platform/AdminHub";
const settings = {
  revision: 3,
  settings: {
    defaultProvider: "openai",
    providers: {
      ollama: {
        endpoint: "https://ollama.example.test",
        model: "fixture",
        enabled: true,
      },
      openai: {
        endpoint: "https://api.openai.com/v1",
        model: "fixture",
        enabled: true,
      },
      anthropic: {
        endpoint: "https://api.anthropic.com/v1",
        model: "fixture",
        enabled: true,
      },
    },
  },
  keyStored: { openai: true },
  encryptedStorageReady: true,
  effective: {
    defaultProvider: "openai",
    providers: [{ id: "openai", model: "fixture", configured: true }],
  },
};
function transport(value: unknown) {
  const fetcher = vi.fn(
    async (_url: unknown, _init?: RequestInit) =>
      new Response(JSON.stringify(value), {
        status: 200,
        headers: { "Content-Type": "application/json" },
      }),
  );
  vi.stubGlobal("fetch", fetcher);
  return fetcher;
}
it("saves inherited defaults and keys without exposing existing keys or retaining new keys in inputs", async () => {
  const f = transport(settings),
    u = userEvent.setup();
  render(<PlatformAI token="fixture-session" />, { wrapper: LocaleProvider });
  await screen.findByText("Encrypted key stored");
  expect(
    screen
      .getAllByLabelText("New API key")
      .every((e) => (e as HTMLInputElement).value === ""),
  ).toBe(true);
  await u.type(screen.getAllByLabelText("New API key")[1], "synthetic-key");
  await u.click(screen.getByRole("button", { name: "Save configuration" }));
  await screen.findByText("Configuration saved");
  const call = f.mock.calls.at(-1)!;
  expect(call[1]?.method).toBe("PUT");
  const body = JSON.parse(call[1]?.body as string);
  expect(body.revision).toBe(3);
  expect(body.keys.openai).toBe("synthetic-key");
  expect(
    (screen.getAllByLabelText("New API key")[1] as HTMLInputElement).value,
  ).toBe("");
});
it("requires shop ID and reason before moving a shop to trash", async () => {
  const f = transport({}),
    changed = vi.fn(),
    u = userEvent.setup();
  render(
    <PlatformShopDetail
      token="fixture-session"
      onChanged={changed}
      data={{
        id: "own-shop",
        name: "Own shop",
        status: "active",
        statusRevision: 4,
        createdAt: "2026-10-06T12:00:00Z",
        urls: {
          storefrontUrl: "https://own-shop.veyndo.ai/",
          studioUrl: "https://app.veyndo.ai/?shop=own-shop#merchant",
        },
        counts: { products: 2, customers: 0, apps: 1 },
        members: [],
        salesChannels: [],
        business: {},
        traffic: [],
        days: 7,
        amounts: [],
        timeline: [],
      }}
    />,
    { wrapper: LocaleProvider },
  );
  await u.click(screen.getByRole("button", { name: "Move to trash" }));
  expect(
    screen.getByRole("button", { name: "Save configuration" }),
  ).toBeDisabled();
  await u.type(screen.getByLabelText("Reason"), "Synthetic test");
  await u.type(screen.getByLabelText("Confirm shop ID"), "own-shop");
  await u.click(screen.getByRole("button", { name: "Save configuration" }));
  await waitFor(() => expect(changed).toHaveBeenCalledOnce());
  expect(JSON.parse(f.mock.calls[0][1]?.body as string)).toEqual({
    status: "archived",
    revision: 4,
    reason: "Synthetic test",
    confirmShopId: "own-shop",
  });
});
it("offers independent merchant and operator entry points", () => {
  render(<AdminHub />, { wrapper: LocaleProvider });
  expect(screen.getByRole("link", { name: /Merchant studio/ })).toHaveAttribute(
    "href",
    "/#login",
  );
  expect(
    screen.getByRole("link", { name: /Platform operations/ }),
  ).toHaveAttribute("href", "#platform");
});
/** The production shape: nothing stored yet, Ollama only as the built-in loopback placeholder, an OpenAI key stored. */
const hosted = {
  revision: 3,
  settings: {
    defaultProvider: "ollama",
    providers: {
      ollama: {
        endpoint: "http://127.0.0.1:11434",
        model: "qwen3.6:35b",
        enabled: true,
      },
      openai: {
        endpoint: "https://api.openai.com/v1",
        model: "gpt-6-sol",
        enabled: true,
      },
      anthropic: {
        endpoint: "https://api.anthropic.com/v1",
        model: "claude-sonnet-5-5",
        enabled: true,
      },
    },
    sovereign: false,
  },
  stored: {
    defaultProvider: "ollama",
    providers: {
      ollama: {
        endpoint: "http://127.0.0.1:11434",
        model: "qwen3.6:35b",
        enabled: true,
      },
    },
  },
  environment: {
    defaultProvider: "ollama",
    providers: {
      ollama: {
        endpoint: "http://127.0.0.1:11434",
        model: "qwen3.6:35b",
        enabled: true,
      },
      openai: {
        endpoint: "https://api.openai.com/v1",
        model: "gpt-6-sol",
        enabled: true,
      },
      anthropic: {
        endpoint: "https://api.anthropic.com/v1",
        model: "claude-sonnet-5-5",
        enabled: true,
      },
    },
    keys: { openai: false, anthropic: false },
    ollama: false,
    loopbackAdmitted: false,
  },
  keyStored: { ollama: false, openai: true, anthropic: false },
  encryptedStorageReady: true,
  effective: null,
};
function routed(
  answer: (url: string, init?: RequestInit) => [number, unknown],
) {
  const fetcher = vi.fn(async (url: unknown, init?: RequestInit) => {
    const [status, body] = answer(String(url), init);
    return new Response(JSON.stringify(body), {
      status,
      headers: { "Content-Type": "application/json" },
    });
  });
  vi.stubGlobal("fetch", fetcher);
  return fetcher;
}
const puts = (f: ReturnType<typeof routed>) =>
  f.mock.calls.filter(([, init]) => init?.method === "PUT");
it("names an unconfigured Ollama default and saves disabled providers beside an OpenAI default without storing placeholders", async () => {
  const f = routed((_url, init) => [
      200,
      init?.method === "PUT" ? hosted : hosted,
    ]),
    u = userEvent.setup();
  render(<PlatformAI token="fixture-session" />, { wrapper: LocaleProvider });
  await screen.findByText("Shops cannot use AI yet");
  expect(
    screen.getAllByText(/Ollama has no server address/).length,
  ).toBeGreaterThan(0);
  // The default provider cannot be switched off; the switch explains why.
  const [ollama, , claude] = screen.getAllByRole("switch", { name: "Enabled" });
  expect(ollama).toBeDisabled();
  await u.selectOptions(screen.getByLabelText("Default provider"), "openai");
  expect(
    screen.getByText(/AI is ready: shops use OpenAI with gpt-6-sol/),
  ).toBeInTheDocument();
  await u.click(ollama);
  await u.click(claude);
  // A disabled provider can no longer be chosen as the default.
  expect(
    screen.getByRole("option", { name: "Ollama (Disabled)" }),
  ).toBeDisabled();
  await u.click(screen.getByRole("button", { name: "Save configuration" }));
  await screen.findByText("Configuration saved");
  const body = JSON.parse(puts(f)[0][1]?.body as string);
  expect(body.settings.defaultProvider).toBe("openai");
  expect(body.settings.providers).toEqual({
    ollama: { enabled: false, endpoint: "", model: "" },
    openai: { enabled: true, endpoint: "", model: "" },
    anthropic: { enabled: false, endpoint: "", model: "" },
  });
});
it("refuses to save a default provider without a key and says what is missing", async () => {
  const f = routed(() => [200, hosted]),
    u = userEvent.setup();
  render(<PlatformAI token="fixture-session" />, { wrapper: LocaleProvider });
  await u.selectOptions(
    await screen.findByLabelText("Default provider"),
    "anthropic",
  );
  expect(
    screen.getAllByText(/No API key: enter one here or set ANTHROPIC_API_KEY/)
      .length,
  ).toBeGreaterThan(0);
  await u.click(screen.getByRole("button", { name: "Save configuration" }));
  expect(
    screen.getByText(
      "Claude is the default but has no API key. Enter a key or choose another default provider.",
    ),
  ).toBeInTheDocument();
  expect(puts(f)).toHaveLength(0);
  await u.type(screen.getAllByLabelText("New API key")[2], "synthetic-key");
  await u.click(screen.getByRole("button", { name: "Save configuration" }));
  await screen.findByText("Configuration saved");
  expect(JSON.parse(puts(f)[0][1]?.body as string).keys.anthropic).toBe(
    "synthetic-key",
  );
});
it("warns about a loopback endpoint and tests a connection without saving", async () => {
  const f = routed((url) =>
      url.endsWith("/api/platform/ai/test")
        ? [
            200,
            {
              provider: "ollama",
              reachable: false,
              reason: "unreachable",
              model: "qwen3.6:35b",
              host: "ollama.example.test",
            },
          ]
        : [200, hosted],
    ),
    u = userEvent.setup();
  render(<PlatformAI token="fixture-session" />, { wrapper: LocaleProvider });
  const [endpoint] = await screen.findAllByLabelText("API endpoint");
  // The inherited placeholder is shown, not filled in as a value.
  expect((endpoint as HTMLInputElement).value).toBe("");
  expect(endpoint).toHaveAttribute("placeholder", "http://127.0.0.1:11434");
  await u.type(endpoint, "http://localhost:11434");
  expect(
    screen.getByText("Use https:// without user name, query or fragment."),
  ).toBeInTheDocument();
  await u.clear(endpoint);
  await u.type(endpoint, "https://ollama.example.test");
  await u.click(screen.getAllByRole("button", { name: "Test connection" })[0]);
  await screen.findByText("ollama.example.test is not reachable");
  const call = f.mock.calls.find(([url]) => String(url).endsWith("/ai/test"))!;
  expect(JSON.parse(call[1]?.body as string)).toEqual({
    provider: "ollama",
    endpoint: "https://ollama.example.test",
    model: "qwen3.6:35b",
    key: "",
  });
  expect(puts(f)).toHaveLength(0);
});
it("shows the server's reason and offers a reload after a concurrent change", async () => {
  let status = 400;
  routed((_url, init) =>
    init?.method === "PUT"
      ? [
          status,
          { errors: [{ detail: "The default provider must be enabled" }] },
        ]
      : [200, settings],
  );
  const u = userEvent.setup();
  render(<PlatformAI token="fixture-session" />, { wrapper: LocaleProvider });
  await u.click(
    await screen.findByRole("button", { name: "Save configuration" }),
  );
  await screen.findByText("The default provider must be enabled");
  status = 409;
  await u.click(screen.getByRole("button", { name: "Save configuration" }));
  await u.click(await screen.findByRole("button", { name: "Reload" }));
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: "Reload" })).toBeNull(),
  );
});
