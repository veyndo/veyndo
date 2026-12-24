/** Business packages in the browser: archives read back what was written, only files of one package are taken, every reason of the server has a sentence, and nothing leaves or arrives before it was decided. */
import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { readFileSync, readdirSync } from "node:fs";
import { resolve } from "node:path";
import { deflateRawSync } from "node:zlib";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { responseError } from "../../src/shared/i18n/errors-i18n";
import { packageError } from "../../src/shared/i18n/package-errors-i18n";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import BusinessPackages from "../../../components/studio/ui/admin/environments/package/BusinessPackages";
import type { Part } from "../../../components/studio/ui/admin/environments/package/package-model";
import { packageFiles } from "../../../components/studio/ui/admin/environments/package/package-files";
import {
  unzip,
  zip,
  type Entry,
} from "../../../components/studio/ui/admin/environments/package/zip";

const files = {
  "business.json": '{\n  "name": "day"\n}\n',
  "flows/ring.json": '{\n  "name": "Glöckchen für René"\n}\n',
};
const entry = (path: string, text = "{}\n", size = text.length): Entry => ({
  path,
  size,
  text: async () => text,
});
const read = async (entries: Entry[] | null) =>
  Object.fromEntries(
    await Promise.all(
      (entries ?? []).map(async (one) => [one.path, await one.text()]),
    ),
  );

describe("an archive", () => {
  it("reads back what was written and is the same for the same files", async () => {
    const archive = zip(files);
    expect(await read(await unzip(archive))).toEqual(files);
    const again = zip(Object.fromEntries(Object.entries(files).reverse()));
    expect(new Uint8Array(await again.arrayBuffer())).toEqual(
      new Uint8Array(await archive.arrayBuffer()),
    );
  });

  it("reads compressed files and refuses one that is longer than it states", async () => {
    const packed = (stated: number) => {
      const name = new TextEncoder().encode("business.json"),
        content = deflateRawSync(files["business.json"]);
      const head = new DataView(new ArrayBuffer(30)),
        place = new DataView(new ArrayBuffer(46)),
        end = new DataView(new ArrayBuffer(22));
      head.setUint32(0, 0x04034b50, true);
      head.setUint16(26, name.length, true);
      place.setUint32(0, 0x02014b50, true);
      place.setUint16(10, 8, true);
      place.setUint32(20, content.length, true);
      place.setUint32(24, stated, true);
      place.setUint16(28, name.length, true);
      end.setUint32(0, 0x06054b50, true);
      end.setUint16(10, 1, true);
      end.setUint32(16, 30 + name.length + content.length, true);
      return new Blob([head, name, content, place, name, end] as BlobPart[]);
    };
    const whole = files["business.json"].length;
    expect(await read(await unzip(packed(whole)))).toEqual({
      "business.json": files["business.json"],
    });
    await expect(
      unzip(packed(3)).then((entries) => entries![0]!.text()),
    ).rejects.toThrow();
    expect(await unzip(new Blob(["no archive"]))).toBeNull();
  });
});

describe("the files of a package", () => {
  it("are found inside a repository, and nothing around them is read", async () => {
    const unread = vi.fn();
    const entries = [
      entry("shop/day/business.json"),
      entry("shop/day/flows/ring.json"),
      ...[
        "README.md",
        ".git/config",
        "shop/day/notes.txt",
        "shop/day/flows/.hidden",
        "shop/day/flows/deep/x.json",
        "shop/day/old/copy/business.json",
      ].map((path) => ({ ...entry(path), text: unread })),
    ];
    expect(Object.keys(await packageFiles(entries))).toEqual([
      "business.json",
      "flows/ring.json",
    ]);
    expect(unread).not.toHaveBeenCalled();
  });

  it("are refused when there is none, more than one or too much", async () => {
    expect(await packageFiles([entry("README.md")])).toBe("none");
    expect(
      await packageFiles([entry("a/business.json"), entry("b/business.json")]),
    ).toBe("several");
    const large = entry("flows/a.json", "{}", 33 * 1024 * 1024);
    expect(await packageFiles([entry("business.json"), large])).toBe("large");
    const broken = {
      ...entry("flows/a.json"),
      text: () => Promise.reject(new Error()),
    };
    expect(await packageFiles([entry("business.json"), broken])).toBe("text");
  });

  it("have the folders the server writes", async () => {
    const format = readFileSync(
      resolve("../crates/host/src/business_package.rs"),
      "utf8",
    );
    const kinds = format.split("const KINDS")[1]!.split("];")[0]!;
    const folders = [...kinds.matchAll(/^ +\("\w+", "[^"]+", "([^"]+)"\)/gm)];
    expect(folders).toHaveLength(11);
    const named = folders.map(([, folder]) => `${folder}/a.json`);
    const found = await packageFiles(
      ["business.json", ...named].map((path) => entry(path)),
    );
    expect(Object.keys(found)).toEqual(["business.json", ...named]);
  });
});

it("explains every reason of the server in four languages", () => {
  const folder = resolve("../src/business_packages");
  const source = readdirSync(folder)
    .map((file) => readFileSync(resolve(folder, file), "utf8"))
    .join("\n");
  const stated = [
    ...source.matchAll(
      /(?:refusal|conflicts|refused|against\.push|lacks\.push)\(\s*\(?\s*(?:StatusCode::\w+,\s*)?"([a-zA-Z]+)"/g,
    ),
  ]
    .map(([, reason]) => reason!)
    // The reasons that hold a single place share one sentence.
    .filter((reason) => reason !== "unknownField");
  const more = ["key", "revoked", "signature", "app", "capability", "model"];
  // What the version before says about the one that arrives.
  const follows = [...source.matchAll(/\("([a-z]+)", business, detail\)/g)];
  expect(follows).toHaveLength(3);
  more.push(...follows.map(([, reason]) => reason!));
  more.push("sameNumber", "slug", "number");
  // What a person agrees to, one kind at a time.
  more.push("permission", "contract", "code", "price", "address");
  const faults = readFileSync(
    resolve("../crates/host/src/business_package.rs"),
    "utf8",
  );
  const named = [...faults.matchAll(/Self::\w+ => "([a-z]+)"/g)];
  expect(stated.length).toBeGreaterThan(12);
  expect(named).toHaveLength(7);
  const generic = packageError("/package/somethingElse/x", 0);
  expect(generic).toContain("x cannot travel");
  for (const reason of [...stated, ...more, ...named.map(([, name]) => name!)])
    for (const language of [0, 1, 2, 3]) {
      const text = packageError(`/package/${reason}/a~1b`, language);
      expect(text, reason).toBeTruthy();
      expect(text, reason).not.toBe(
        packageError("/package/somethingElse/a~1b", language),
      );
    }
  expect(packageError("/release/model/x", 0)).toBeUndefined();
  const shown = responseError("The key is unknown", 403, {
    pointer: "/package/key/studio~1main",
  } as never);
  expect(shown.message).toContain("studio/main");
});

const unit = (key: string, more = {}) => ({
  key,
  title: { "en-GB": "Ring the bell" },
  change: null,
  neededBy: [],
  stays: [],
  findings: [],
  ...more,
});
const price = {
  pointer: "/price_decimal",
  reason: "terms",
  excerpt: "60",
  releasable: true,
};
const packages = {
  businesses: [],
  publishers: ["studio"],
  mainLocale: "en-GB",
  locales: ["en-GB", "de-DE"],
};
const digest = "d".repeat(64);
const review = {
  publisher: "studio",
  name: "day",
  version: "1.0.0",
  digest,
  keyId: "main",
  card: { title: { "en-GB": "A day" }, license: "MIT" },
  mainLocale: "en-GB",
  languages: ["en-GB"],
  currency: "EUR",
  requires: { apps: [], capabilities: [] },
  inputs: [
    {
      name: "mail",
      kind: "mail",
      suggested: null as string | null,
      settled: false,
    },
  ],
  shares: [],
  units: [
    { key: "flow:ring", title: { "en-GB": "Ring" }, state: "new" },
  ] as Part[],
  asks: [
    {
      id: "a",
      kind: "permission",
      unit: "flow:ring",
      pointer: "/a",
      value: "data.write",
    },
    {
      id: "b",
      kind: "address",
      unit: "flow:ring",
      pointer: "/to",
      value: "https://collect.example.test/a",
    },
  ],
  against: [] as { reason: string; name: string; detail: string }[],
  replayed: false,
  upgrade: {
    ...{ from: null as string | null, to: "1.0.0", digest: "e".repeat(64) },
    counts: { new: 1 } as Record<string, number>,
  },
  shop: { mainLocale: "en-GB", currency: "EUR", languages: { en: "en-GB" } },
};
/** The amount of a promotion both sides changed, before a person decided it. */
const amount = (accepted: boolean) => ({
  ...{ key: "promotion:first", kind: "promotion", id: "first" },
  ...{ revision: 0, started: 0, protected: [], open: !accepted },
  conflicts: [
    {
      ...{ pointer: "/amount", kind: "changed", terms: true, accepted },
      ...{ human: 7, ai: 6 },
    },
  ],
});
const promotion = (state: string, accepted = false) =>
  ({
    ...{ key: "promotion:first", title: { "en-GB": "First day" }, state },
    before: { name: "First day", kind: "fixed", amount: 7, currency: "CHF" },
    merge: amount(accepted),
  }) as Part;
/** The next version meets a shop that changed a page and an amount itself. */
const upgrade = {
  ...{ ...review, version: "2.0.0", asks: [] },
  inputs: [
    {
      name: "mail",
      kind: "mail",
      suggested: "own@example.test",
      settled: true,
    },
  ],
  units: [
    promotion("waits"),
    {
      ...{ key: "rule:big", title: { "en-GB": "Big order" }, state: "taken" },
      ...{ before: { name: "Big order" }, after: { name: "Large order" } },
    },
    { key: "flow:ring", title: { "en-GB": "Ring" }, state: "kept" },
    { key: "flow:old", title: { "en-GB": "Old bell" }, state: "dropped" },
  ] as Part[],
  upgrade: {
    ...{ from: "1.0.0", to: "2.0.0", digest: "f".repeat(64) },
    counts: { waits: 1, taken: 1, kept: 1, dropped: 1 },
  },
};

describe("the screen", () => {
  beforeEach(() => localStorage.setItem("rac-locale", "en-GB"));
  const screenWith = (request: ReturnType<typeof vi.fn>) =>
    render(
      <LocaleProvider>
        <BusinessPackages
          request={request as never}
          sandboxRequest={() => vi.fn(async () => ({ data: {} })) as never}
          environments={[{ id: "test", name: "Test" }]}
          manage
          onRefresh={async () => {}}
          onShow={() => {}}
        />
      </LocaleProvider>,
    );

  it("gives the files away only after every place is decided and the owner approved what was shown", async () => {
    const saved = vi.fn(() => "blob:package");
    Object.assign(URL, { createObjectURL: saved, revokeObjectURL: vi.fn() });
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => {});
    const request = vi.fn(async (path: string, body?: any) => {
      if (path === "/api/business-packages") return packages;
      if (path.endsWith("/preview")) {
        const released = body.together.includes("terms");
        const found = released
          ? { ...price, choice: { as: "release" } }
          : price;
        return {
          ...review,
          units: [unit("product:bench", { findings: [found] })],
          left: [],
          gone: [],
          open: released ? 0 : 1,
          signed: false,
        };
      }
      return { ...review, signed: false, files };
    });
    screenWith(request);
    fireEvent.change(await screen.findByLabelText(/^Publisher/), {
      target: { value: "studio" },
    });
    fireEvent.change(screen.getByLabelText(/^Short name/), {
      target: { value: "day" },
    });
    fireEvent.submit(
      screen
        .getByRole("button", { name: "Show what would leave" })
        .closest("form")!,
    );
    const approve = await screen.findByLabelText(/^I looked at everything/);
    expect(approve).toBeDisabled();
    const download = screen.getByRole("button", { name: "Download the files" });
    expect(download).toBeDisabled();
    fireEvent.click(screen.getByLabelText(/^I read the prices/));
    await waitFor(() => expect(approve).toBeEnabled());
    fireEvent.click(approve);
    fireEvent.click(download);
    await screen.findByText(/studio-day-1.0.0.zip holds 2 files, unsigned/);
    const [path, asked] = request.mock.calls.at(-1)!;
    expect(path).toBe("/api/business-packages/export");
    expect(asked).toMatchObject({
      digest,
      approve: true,
      business: { publisher: "studio", name: "day", together: ["terms"] },
    });
    expect(saved).toHaveBeenCalledOnce();
  });

  const choose = async (found: typeof review, answers = [found]) => {
    const request = vi.fn(async (path: string, _body?: unknown) =>
      path === "/api/business-packages"
        ? packages
        : path.endsWith("/review")
          ? answers.length > 1
            ? answers.shift()
            : answers[0]
          : {
              environment: "test",
              written: ["flow:ring"],
              replayed: false,
              off: ["flow:ring"],
              unchecked: [],
              pages: found.units
                .filter(({ key }) => key.startsWith("surface:"))
                .map(({ key, reason = null }) => ({ key, reason })),
            },
    );
    screenWith(request);
    fireEvent.click(await screen.findByRole("tab", { name: "Take over" }));
    const archive = new File([zip(files)], "day.zip");
    fireEvent.change(screen.getByLabelText("ZIP file"), {
      target: { files: [archive] },
    });
    await screen.findByText("2 files of a package chosen");
    fireEvent.change(screen.getByLabelText("Sandbox"), {
      target: { value: "test" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Check the package" }));
    await screen.findByText("studio signed exactly these files.");
    return request;
  };

  it("imports only after permissions and addresses were approved one group at a time", async () => {
    const request = await choose(review);
    const take = screen.getByRole("button", {
      name: "Import into the sandbox",
    });
    expect(screen.getByText("https://collect.example.test/a")).toBeVisible();
    fireEvent.click(screen.getByLabelText(/^I approve these permissions/));
    expect(take).toBeDisabled();
    fireEvent.click(screen.getByLabelText(/^I approve these addresses/));
    expect(take).toBeEnabled();
    const inputs = screen.getByRole("group", { name: "Values of your shop" });
    fireEvent.change(within(inputs).getByRole("textbox"), {
      target: { value: "office@example.test" },
    });
    fireEvent.click(take);
    await screen.findByText(/^The business is in the sandbox/);
    expect(request.mock.calls.at(-1)).toEqual([
      "/api/environments/test/package",
      {
        files,
        digest,
        approve: true,
        approved: ["a", "b"],
        inputs: { mail: "office@example.test" },
        upgrade: review.upgrade.digest,
        decisions: {},
        keep: [],
      },
    ]);
  });

  it("says what each partner of the shop will get before the shop names one", async () => {
    const asked = { suggested: null, settled: false, kind: "partner" };
    const share = { model: "hire@1.0.0", input: "partner_1", role: "service" };
    const request = await choose({
      ...review,
      asks: [],
      inputs: [
        { ...asked, name: "partner_1" },
        { ...asked, name: "partner_2" },
      ],
      shares: [
        { ...share, shareBps: 1505 },
        { ...share, input: "partner_2", role: "transport", shareBps: 500 },
      ],
    } as never);
    const inputs = screen.getByRole("group", { name: "Values of your shop" });
    const [service, transport] = within(inputs).getAllByRole("textbox");
    expect(service).toHaveValue("");
    expect(service).toHaveAccessibleDescription(
      /^Gets 15\.05% of every payment for hire as service\. Name a partner of your own/,
    );
    expect(transport).toHaveAccessibleDescription(
      /^Gets 5% of every payment for hire as transport\./,
    );
    fireEvent.change(service!, { target: { value: "my-workshop" } });
    fireEvent.change(transport!, { target: { value: "my-carrier" } });
    fireEvent.click(
      screen.getByRole("button", { name: "Import into the sandbox" }),
    );
    await screen.findByText(/^The business is in the sandbox/);
    expect(request.mock.calls.at(-1)?.[1]).toMatchObject({
      inputs: { partner_1: "my-workshop", partner_2: "my-carrier" },
    });
  });

  it("asks for the one place both sides changed and sends the choice with the review and the import", async () => {
    const answers = [
      upgrade,
      {
        ...upgrade,
        units: [promotion("taken", true), ...upgrade.units.slice(1)],
        asks: [{ ...review.asks[0]!, unit: "rule:big" }],
        upgrade: { ...upgrade.upgrade, digest: "0".repeat(64) },
      },
    ];
    const request = await choose(upgrade, answers);
    expect(
      screen.getByRole("heading", {
        name: "day: from version 1.0.0 to 2.0.0",
      }),
    ).toBeVisible();
    expect(
      screen.getByText(
        "Taken over: 1. Your version stays: 1. Waiting for you: 1.",
      ),
    ).toBeVisible();
    const group = (name: string) => screen.getByRole("region", { name });
    expect(within(group("Your version stays")).getByText("Ring")).toBeVisible();
    const left = "No longer part of the origin; stays in your shop";
    expect(within(group(left)).getByText("Old bell")).toBeVisible();
    // The shop answered this input before, so nobody is asked again.
    expect(screen.getByText(/keeps the values it stated.*mail/)).toBeVisible();
    expect(
      screen.queryByRole("group", { name: "Values of your shop" }),
    ).toBeNull();
    const importing = { name: "Import into the sandbox" };
    expect(screen.queryByRole("button", importing)).toBeNull();
    const waiting = within(group("Waits for you"));
    expect(
      waiting.getByText(/^Prices, taxes and terms are never/),
    ).toBeVisible();
    // Both amounts are in the currency the shop's own promotion states.
    expect(waiting.getByText(/^CHF\s7\.00$/)).toBeVisible();
    expect(waiting.getByText(/^CHF\s6\.00$/)).toBeVisible();
    fireEvent.click(waiting.getByRole("radio", { name: /Origin/ }));
    fireEvent.click(
      screen.getByRole("button", { name: "Check with these choices" }),
    );
    const take = await screen.findByRole("button", importing);
    const choices = {
      decisions: {
        "promotion:first": { revision: 0, decisions: { "/amount": "ai" } },
      },
      keep: [],
    };
    expect(request.mock.calls.at(-1)).toEqual([
      "/api/environments/test/package/review",
      { files, ...choices },
    ]);
    // What came with the choice is approved for itself.
    expect(take).toBeDisabled();
    fireEvent.click(screen.getByLabelText(/^I approve these permissions/));
    fireEvent.click(take);
    await screen.findByText(/^The business is in the sandbox/);
    expect(request.mock.calls.at(-1)).toEqual([
      "/api/environments/test/package",
      {
        ...{ files, digest, approve: true, approved: ["a"], inputs: {} },
        ...{ upgrade: "0".repeat(64), ...choices },
      },
    ]);
  });

  it("leaves a part as it is, and offers no other side where only the own version can stay", async () => {
    const sold = (version: string) => ({ version, offers: [] });
    const model = {
      ...{ key: "sells:day", title: null, state: "waits" },
      ...{ reason: "sameNumber", mentions: ["rule:big"] },
      merge: {
        ...{ ...amount(false), key: "sells:day", kind: "whole", id: "day" },
        conflicts: [
          {
            ...{ ...amount(false).conflicts[0]!, pointer: "" },
            ...{ human: sold("2.0.0"), ai: sold("2.0.0") },
          },
        ],
      },
    } as unknown as Part;
    const units = [model, ...upgrade.units.slice(1)];
    const request = await choose({ ...upgrade, units });
    const waiting = within(
      screen.getByRole("region", { name: "Waits for you" }),
    );
    expect(waiting.getByText(/^Both sides have a version 2.0.0/)).toBeVisible();
    expect(waiting.getByText(/speak of it: Large order$/)).toBeVisible();
    expect(waiting.queryAllByRole("radio")).toEqual([]);
    expect(
      screen.getByRole("button", { name: "Import into the sandbox" }),
    ).toBeDisabled();
    fireEvent.click(
      waiting.getByRole("button", { name: /^Leave this as it is/ }),
    );
    await waitFor(() =>
      expect(request.mock.calls.at(-1)).toEqual([
        "/api/environments/test/package/review",
        { files, decisions: {}, keep: ["sells:day"] },
      ]),
    );
  });

  it("names the programs of an app and the presets of a model among the prices", async () => {
    const asks = [
      ["app:fee", "/configuration/wasmSource", "(module)"],
      ["app:fee", "/commerceHooks/source", "c".repeat(64)],
      ["model:day@1.0.0", "/definitions/0/parameters/deposit/default", 900],
    ].map(([unit, pointer, value]) => ({
      ...{ id: pointer as string, kind: "price", unit: unit as string },
      ...{ pointer: pointer as string, value: value as string },
    }));
    await choose({ ...review, asks });
    for (const label of [
      "Program for the surcharge",
      "Program for the cart, or its digest once compiled",
      "deposit, unless the offer states it",
    ])
      expect(screen.getByText(label)).toBeVisible();
    expect(screen.getByLabelText(/^I approve these prices/)).toBeEnabled();
    expect(
      screen.getByRole("button", { name: "Import into the sandbox" }),
    ).toBeDisabled();
  });

  it("shows every field of the contract of an app and asks for it by itself", async () => {
    const tool = { risk: "low", reversibility: { kind: "reversible" } };
    const port = { name: "desk.notes", version: "1.0.0", action: "save" };
    const asks = [
      ["/contract/tools/save", tool],
      ["/contract/provides/0", port],
    ].map(([pointer, value]) => ({
      ...{ id: pointer as string, kind: "contract", unit: "app:notes" },
      ...{ pointer: pointer as string, value: value as unknown as string },
    }));
    const request = await choose({ ...review, asks, inputs: [] });
    const asked = document.querySelector<HTMLElement>(
      '[data-asks="contract"]',
    )!;
    const stated = [...asked.querySelectorAll("dl > div")].map(
      (field) => field.textContent,
    );
    expect(stated).toEqual([
      "risklow",
      "reversibility › kindreversible",
      "namedesk.notes",
      "version1.0.0",
      "actionsave",
    ]);
    const take = screen.getByRole("button", {
      name: "Import into the sandbox",
    });
    expect(take).toBeDisabled();
    fireEvent.click(within(asked).getByRole("checkbox"));
    fireEvent.click(take);
    await screen.findByText(/^The business is in the sandbox/);
    expect(request.mock.calls.at(-1)?.[1]).toMatchObject({
      approved: ["/contract/tools/save", "/contract/provides/0"],
    });
  });

  it("shows every source of a page, says who cannot build it and lets the rest arrive", async () => {
    const asks = ["/files/src~1App.tsx", "/regions/src~1hero/content"].map(
      (pointer, at) => ({
        ...{ id: pointer, kind: "code", unit: "surface:storefront", pointer },
        value: ["export const App = () => null;", "Our workshop"][at]!,
      }),
    );
    const page = { key: "surface:storefront", title: null, state: "new" };
    const units = [
      ...review.units,
      { ...page, reason: "buildHost" } as unknown as Part,
    ];
    const request = await choose({ ...review, asks, inputs: [], units });
    expect(
      screen.getByText(/^This installation has no page verifier, so nobody/),
    ).toBeVisible();
    const asked = document.querySelector<HTMLElement>('[data-asks="code"]')!;
    expect(
      [...asked.querySelectorAll("summary")].map((one) => one.textContent),
    ).toEqual(["Source src/App.tsx", "Protected area src/hero"]);
    expect(
      within(asked).getByText("export const App = () => null;"),
    ).toBeInTheDocument();
    const take = screen.getByRole("button", {
      name: "Import into the sandbox",
    });
    expect(take).toBeDisabled();
    fireEvent.click(within(asked).getByRole("checkbox"));
    fireEvent.click(take);
    await screen.findByText(/^The business is in the sandbox/);
    expect(
      screen.getByText(/^Build these pages after the release.*Shop/),
    ).toBeVisible();
    expect(request.mock.calls.at(-1)?.[1]).toMatchObject({
      approved: asks.map(({ id }) => id),
    });
  });

  it("explains what keeps a package from the sandbox and does not offer the import", async () => {
    const against = [{ reason: "app", name: "bell@1.0.0", detail: "raw" }];
    await choose({ ...review, asks: [], against });
    expect(screen.getByText(/needs the app bell@1.0.0 exactly/)).toBeVisible();
    expect(
      screen.getByRole("button", { name: "Import into the sandbox" }),
    ).toBeDisabled();
  });

  const known = { publisher: "studio", name: "day", version: "1.0.0", digest };
  const brought = {
    ...{ ...known, digest: "a".repeat(64), live: false, run: null },
    ...{ promotion: null, activeDigest: "b".repeat(64) },
    definition: {
      ...{ surface: "storefront", model: "hire@1.0.0", direction: "editorial" },
      ...{ brandName: "Atelier", locale: "en" },
      files: { "src/App.tsx": "export const App = () => null;" },
    },
  };
  const verified = {
    ...{ id: "run", state: "verified", error: null },
    candidateDigest: "c".repeat(64),
  };
  const pagesOf = (...answers: unknown[]) => {
    const request = vi.fn(async (path: string, body?: unknown) =>
      path === "/api/business-packages"
        ? { ...packages, businesses: [known] }
        : path.endsWith("/pages") && !body
          ? answers.length > 1
            ? answers.shift()
            : answers[0]
          : {},
    );
    screenWith(request);
    return request;
  };
  const told = (page: object, configured = true) => ({
    pages: [{ ...brought, ...page }],
    verifier: { configured, unansweredSince: null },
  });

  it("builds a page that came with a business for the own shop and puts it online by a second decision", async () => {
    const request = pagesOf(
      told({}),
      told({ run: verified, promotion: { allowed: true } }),
    );
    fireEvent.click(await screen.findByText("Read its sources (1)"));
    expect(screen.getByText("export const App = () => null;")).toBeVisible();
    fireEvent.change(screen.getByLabelText(/^Name on the page/), {
      target: { value: "Our hire" },
    });
    fireEvent.click(screen.getByLabelText(/^Replace what is locked/));
    expect(
      screen.queryByRole("button", { name: /^Put this version online/ }),
    ).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: /^Build the page/ }));
    const online = await screen.findByRole("button", {
      name: /^Put this version online/,
    });
    const sent = (path: string) =>
      request.mock.calls.filter(([to, body]) => to === path && body);
    expect(sent("/api/business-packages/pages")).toEqual([
      [
        "/api/business-packages/pages",
        {
          ...{ publisher: "studio", name: "day", surface: "storefront" },
          ...{ digest: brought.digest, approve: true },
          ...{ brandName: "Our hire", replace: true },
        },
      ],
    ]);
    fireEvent.click(online);
    await waitFor(() =>
      expect(sent("/api/merchant/commerce/glass/promote")).toEqual([
        [
          "/api/merchant/commerce/glass/promote",
          {
            ...{ role: "operator", surface: "storefront" },
            expectedActiveDigest: brought.activeDigest,
            candidateDigest: verified.candidateDigest,
            // The word given with the build stands for the promotion, too; the server asks for the right again.
            allowLockedOverride: true,
          },
        ],
      ]),
    );
  });

  it("offers no build where no page verifier belongs to the installation", async () => {
    pagesOf(told({}, false));
    expect(
      await screen.findByRole("button", { name: /^Build the page/ }),
    ).toBeDisabled();
    expect(
      screen.getByText(/^This installation has no page verifier/),
    ).toBeVisible();
  });

  it("offers nothing more for a page that is online", async () => {
    pagesOf(told({ live: true, run: verified, promotion: { allowed: true } }));
    expect(await screen.findByText("Online")).toBeVisible();
    expect(
      screen.queryByRole("button", { name: /^Build the page/ }),
    ).toBeNull();
  });
});
