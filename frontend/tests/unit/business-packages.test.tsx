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
  inputs: [{ name: "mail", kind: "mail", suggested: null }],
  units: [{ key: "flow:ring", title: { "en-GB": "Ring" }, state: "new" }],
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

  const choose = async (found: typeof review) => {
    const request = vi.fn(async (path: string) =>
      path === "/api/business-packages"
        ? packages
        : path.endsWith("/review")
          ? found
          : {
              environment: "test",
              written: ["flow:ring"],
              replayed: false,
              off: ["flow:ring"],
              unchecked: [],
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
      },
    ]);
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

  it("explains what keeps a package from the sandbox and does not offer the import", async () => {
    const against = [{ reason: "app", name: "bell@1.0.0", detail: "raw" }];
    await choose({ ...review, asks: [], against });
    expect(screen.getByText(/needs the app bell@1.0.0 exactly/)).toBeVisible();
    expect(
      screen.getByRole("button", { name: "Import into the sandbox" }),
    ).toBeDisabled();
  });
});
