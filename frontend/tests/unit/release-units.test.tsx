/** The release review names business models, offers and pools, states the agreements that keep their terms and shows what a past release consisted of. */
import {
  fireEvent,
  render,
  renderHook,
  screen,
  within,
} from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { responseError } from "../../src/shared/i18n/errors-i18n";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import EnvironmentManager from "../../../components/studio/ui/admin/environments/EnvironmentManager";
import {
  lockedModel,
  modelsOnSale,
  unitKind,
  unitName,
} from "../../../components/studio/ui/admin/environments/release-units";
import { changedValues } from "../../../components/studio/ui/admin/environments/release-values";
import { useValueText } from "../../../components/studio/ui/admin/environments/useValueText";

/** Where the server refuses a release or taking one back. */
const REFUSING = [
  "src/modular_commerce/release_units.rs",
  "components/studio/src/service/staging/release.rs",
  "components/studio/src/service/staging/origins.rs",
  "components/studio/src/service/staging/products.rs",
  "components/studio/src/service/staging/take_back.rs",
  "components/studio/src/store/staging_assets.rs",
  "components/studio/src/store/staging_categories.rs",
];
/** Refusals about the whole release, which name no part of it. */
const NAMELESS = new Set(["looked", "nothing", "taken"]);
const tariff = (minorPerUnit: number) => ({
  id: "fleet",
  version: minorPerUnit === 2 ? "1.0.0" : "2.0.0",
  definition: {
    values: {
      commitments: [
        {
          lineId: "usage",
          commitment: "meter_usage",
          charge: "usage",
          tariff: { currency: "EUR", unit: "kWh", minorPerUnit },
        },
      ],
    },
  },
  lock: { compiled: minorPerUnit },
});
const model = "model:fleet@2.0.0";
const offer = "offer:offer:fleet@2.0.0";
const open = [{ model: "fleet", version: "1.0.0", open: 1250 }];
const changes = [
  {
    key: model,
    before: null,
    after: tariff(5),
    digest: "a",
    conflict: false,
    agreements: open,
    needs: [],
    replaces: { key: "model:fleet@1.0.0", value: tariff(2) },
  },
  {
    key: offer,
    before: null,
    after: { id: "offer:fleet@2.0.0", modelLockId: "fleet@2.0.0" },
    digest: "b",
    conflict: false,
    agreements: [{ ...open[0], open: 0 }],
    needs: [model],
  },
  {
    key: "settings",
    before: { activeBusinessModels: [{ id: "fleet", version: "1.0.0" }] },
    after: { activeBusinessModels: [{ id: "fleet", version: "2.0.0" }] },
    digest: "c",
    conflict: false,
    agreements: [{ ...open[0], open: 1 }],
    needs: [model, offer],
  },
  {
    key: "pool:bicycle",
    before: { resourceKey: "bicycle", totalCapacity: 40, unit: "Stück" },
    after: { resourceKey: "bicycle", totalCapacity: 60, unit: "Stück" },
    digest: "d",
    conflict: false,
  },
];
const contents = {
  origin: "release",
  createdAt: "2026-12-20T10:00:00Z",
  parent: { id: "before" },
  software: { version: "0.5.0" },
  requires: {
    capabilities: [{ id: "usage.metering", version: "1.0.0" }],
    apps: [],
  },
  mainLocale: "en-GB",
  units: [
    { key: model, change: "added", value: tariff(5) },
    {
      key: "flow:tag",
      change: "changed",
      value: { name: { en: "Tag rentals" } },
    },
    { key: "product:bag", change: null },
  ],
  removed: [{ key: "rule:old" }],
};
const answers = (path: string) =>
  path.endsWith("/diff")
    ? { mainLocale: "en-GB", limit: 3, changes }
    : path === "/api/releases/done"
      ? contents
      : {
          releases: [
            {
              id: "done",
              environment: "draft",
              selections: [model, "settings"],
              createdAt: "2026-12-20T10:00:00Z",
              recorded: true,
            },
            {
              id: "early",
              environment: "draft",
              selections: ["flow:tag"],
              createdAt: "2026-11-20T10:00:00Z",
              recorded: false,
            },
          ],
        };
const open_review = () => {
  const request = vi.fn(async (path: string, body?: unknown) =>
    path === "/api/releases" && body
      ? { id: "done", written: true }
      : answers(path),
  );
  render(
    <EnvironmentManager
      request={request}
      environments={[{ id: "draft", name: "Draft" }]}
      onRefresh={async () => {}}
      onSelect={() => {}}
      role="owner"
    />,
    { wrapper: LocaleProvider },
  );
  return request;
};

describe("release review of a business model", () => {
  beforeEach(() => localStorage.setItem("rac-locale", "en-GB"));

  it("names each unit, its open agreements and the version on sale after the release", async () => {
    open_review();
    const both = await screen.findAllByRole("checkbox", {
      name: "fleet, version 2.0.0",
    });
    expect(both).toHaveLength(2);
    expect(screen.getByText("Business model")).toBeVisible();
    expect(screen.getByText("Offer")).toBeVisible();
    expect(
      screen.getByText(
        "1,250 open agreements stay on fleet, version 1.0.0, and keep their terms.",
      ),
    ).toBeVisible();
    expect(
      screen.getByText("No agreement is open on fleet, version 1.0.0."),
    ).toBeVisible();
    expect(
      screen.getByText(
        "1 open agreement stays on fleet, version 1.0.0, and keeps its terms.",
      ),
    ).toBeVisible();
    expect(
      screen.getByText("On sale after the release: fleet, version 2.0.0"),
    ).toBeVisible();
    expect(
      screen.getByRole("checkbox", { name: "bicycle (60 Stück)" }),
    ).toBeEnabled();
    const row = (field: string) => screen.getByText(field).closest("div")!;
    expect(
      row("Measure and bill the usage · Price per further unit"),
    ).toHaveTextContent("€0.02 €0.05");
    expect(row("Active business models · fleet · Version")).toHaveTextContent(
      "1.0.0 2.0.0",
    );
    expect(row("Capacity")).toHaveTextContent("40 60");
    expect(
      screen.getByText("Compared with fleet, version 1.0.0:"),
    ).toBeVisible();
  });

  it("selects what a change needs and refuses more than one release publishes", async () => {
    const request = open_review();
    const settings = await screen.findByRole("checkbox", {
      name: "Shop settings",
    });
    fireEvent.click(settings);
    expect(
      screen.getByText(
        "Can only be released together with: Business model: fleet, version 2.0.0; Offer: fleet, version 2.0.0",
      ),
    ).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: "Select these too" }));
    expect(screen.queryByText(/Can only be released/)).toBeNull();
    const release = screen.getByRole("button", { name: /· 3$/ });
    expect(release).toBeEnabled();
    fireEvent.click(screen.getByRole("button", { name: "Select all" }));
    expect(
      screen.getByText(/A release publishes at most 3 changes/),
    ).toBeVisible();
    expect(screen.getByRole("button", { name: /· 4$/ })).toBeDisabled();
    fireEvent.click(screen.getByRole("checkbox", { name: /bicycle/ }));
    fireEvent.click(screen.getByRole("button", { name: /· 3$/ }));
    expect(request).toHaveBeenCalledWith("/api/environments/draft/release", {
      approve: true,
      selections: [
        { key: model, digest: "a" },
        { key: offer, digest: "b" },
        { key: "settings", digest: "c" },
      ],
    });
  });

  it("shows what the shop consisted of after a past release", async () => {
    const request = open_review();
    expect(
      await screen.findByText(
        /Business model: fleet, version 2.0.0; Shop settings/,
      ),
    ).toBeVisible();
    expect(
      screen.getByText("The contents of this release were not recorded."),
    ).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: "Show contents" }));
    const region = within(
      await screen.findByRole("region", { name: /Contents of the release of/ }),
    );
    expect(region.getByText(/3 parts · Software version 0.5.0/)).toBeVisible();
    expect(
      region.getByText("The models on sale need: usage.metering 1.0.0"),
    ).toBeVisible();
    expect(
      region.getByText("Tag rentals", { selector: "strong" }),
    ).toBeVisible();
    expect(region.getByText("Removed")).toBeVisible();
    expect(region.getByText("Product · 1")).toBeInTheDocument();
    fireEvent.click(
      screen.getByRole("button", { name: "Record the current state" }),
    );
    await vi.waitFor(() =>
      expect(request).toHaveBeenCalledWith("/api/releases", {}),
    );
  });
});

describe("a refused release", () => {
  const refused = (pointer?: string, detail = "Server text") =>
    responseError(detail, 409, { kind: "conflict", pointer }).message;

  it("names what is missing in the language of the merchant", () => {
    localStorage.setItem("rac-locale", "en-GB");
    expect(refused("/release/model/fleet@2.0.0")).toBe(
      "fleet@2.0.0 is neither live nor part of this release. Select it too. Nothing was published.",
    );
    expect(refused("/release/version/offer:a~1b")).toMatch(/^offer:a\/b is /);
    expect(
      responseError("Server text", 400, {
        kind: "validation_error",
        pointer: "/release/renews/fleet@2.0.0",
      }).message,
    ).toMatch(/^fleet@2\.0\.0 cannot go on sale in this shop: one of its /);
    localStorage.setItem("rac-locale", "de-DE");
    expect(refused("/release/binding/fleet@2.0.0")).toMatch(
      /^fleet@2\.0\.0 braucht eine App/,
    );
    expect(
      refused(
        undefined,
        "This offer has changed since it was put in the cart; take it out and add it again",
      ),
    ).toMatch(/^Dieses Angebot hat sich geändert/);
    expect(refused("/release/other/fleet")).toBe(refused());
  });

  it("has a text in every language for every reason the server states", () => {
    const server = REFUSING.map((file) =>
      readFileSync(resolve("..", file), "utf8"),
    ).join();
    const stated = [
      ...server.matchAll(/(?:refused|pointer)\(\s*"([a-z]+)"/g),
      ...server.matchAll(/"\/release\/([a-z]+)["/]/g),
    ].map(([, reason]) => reason);
    expect(new Set(stated)).toEqual(
      new Set([
        "app",
        "binding",
        "business",
        "code",
        "file",
        "live",
        "looked",
        "model",
        "needed",
        "nothing",
        "number",
        "offer",
        "origin",
        "product",
        "renews",
        "rule",
        "sale",
        "size",
        "takeback",
        "taken",
        "unit",
        "values",
        "version",
      ]),
    );
    for (const locale of ["en-GB", "de-DE", "fr-FR", "es-ES"]) {
      localStorage.setItem("rac-locale", locale);
      for (const reason of stated) {
        const text = refused(`/release/${reason}/fleet@2.0.0`);
        if (NAMELESS.has(reason!)) expect(text).not.toBe(refused());
        else expect(text, `${reason} ${locale}`).toContain("fleet@2.0.0");
      }
    }
  });
});

describe("release units", () => {
  it("reads kind, name and version from the key and the content", () => {
    expect(unitKind("appdata:site_builder:pages:home")).toBe("page");
    expect(unitKind("appdata:care:guides:one")).toBe("appdata");
    expect(unitKind("constructor:x")).toBeUndefined();
    expect(lockedModel("fleet@1.0.0+ab12")).toEqual({
      id: "fleet",
      version: "1.0.0",
    });
    expect(lockedModel("none")).toBeUndefined();
    const app = { manifest: { name: { "it-IT": "Cura" } } };
    expect(unitName("app:care", app, "de-DE", "it-IT")).toBe("Cura");
    expect(unitName("asset:one", { filename: "a.png" }, "de-DE", "")).toBe(
      "a.png",
    );
    expect(unitName("settings", {}, "de-DE", "")).toBe("");
    expect(modelsOnSale({ activeBusinessModels: [{ id: 1 }, null] })).toEqual(
      [],
    );
  });

  const read = (key: string, before: unknown, after: unknown) =>
    changedValues(key, before, after).map((one) => [
      one.path.map((step) => step.name).join("."),
      one.before,
      one.after,
    ]);

  it("lists every single value that differs, of a model without its compiled lock", () => {
    expect(read(model, tariff(2), tariff(5))).toEqual([
      ["values.commitments.usage.tariff.minorPerUnit", 2, 5],
    ]);
    const made = (id: string, minorPerUnit: number) => ({
      id,
      modelLockId: id,
      digest: id,
      parameters: { minorPerUnit },
      active: true,
    });
    expect(read(offer, made("a", 2), made("b", 5))).toEqual([
      ["parameters.minorPerUnit", 2, 5],
    ]);
    // A list of plain values is one value.
    expect(read("pool:a", { a: [1] }, { a: [1, "x"], b: {} })).toEqual([
      ["a", [1], [1, "x"]],
      ["b", undefined, {}],
    ]);
  });

  it("follows an entry of a list by its name and not by its place", () => {
    const sale = (...models: [string, string][]) => ({
      activeBusinessModels: models.map(([id, version]) => ({ id, version })),
    });
    // Without the first entry, the others are still themselves.
    expect(
      read("settings", sale(["a", "1"], ["b", "1"]), sale(["b", "2"])),
    ).toEqual([
      ["activeBusinessModels.a.version", "1", undefined],
      ["activeBusinessModels.b.version", "1", "2"],
    ]);
    // A new order alone is a change of the list.
    expect(
      read(
        "settings",
        sale(["a", "1"], ["b", "1"]),
        sale(["b", "1"], ["a", "1"]),
      ),
    ).toEqual([["activeBusinessModels", ["a", "b"], ["b", "a"]]]);
    // An entry that holds nothing but its name is named itself.
    expect(read("settings", { taxes: [] }, { taxes: [{ id: "low" }] })).toEqual(
      [["taxes", undefined, "low"]],
    );
  });

  it("reads the texts of a product once, wherever its main language is stated", () => {
    const row = (language_id: string, description: string | null) => ({
      language_id,
      name: description && "Box",
      description,
    });
    const box = (description: string, ...translations: object[]) => ({
      name: "Box",
      description,
      translations,
    });
    const main = [["description", "Screws", "Screws and seals"]];
    // An imported product states its main language only itself, and a language without a text says nothing.
    expect(
      read(
        "product:box",
        box("Screws", row("de", "Schrauben")),
        box("Screws and seals", row("de", "Schrauben"), row("fr", null)),
      ),
    ).toEqual(main);
    // A product of the shop repeats it among its translations.
    expect(
      read(
        "product:box",
        box("Screws", row("en", "Screws")),
        box("Screws and seals", row("en", "Screws and seals")),
      ),
    ).toEqual([["translations.en.description", "Screws", "Screws and seals"]]);
    // An empty text is a text: it does not fall back to the main language.
    expect(
      read("product:box", box("Screws"), box("Screws", row("de", ""))),
    ).toContainEqual(["translations.de.description", undefined, ""]);
  });

  const wording = (locale: string, before: object, after: object) => {
    localStorage.setItem("rac-locale", locale);
    const { result } = renderHook(
      () => useValueText("settings", before, after, { mainLocale: "de-DE" }),
      { wrapper: LocaleProvider },
    );
    return changedValues("settings", before, after).map((one) =>
      [
        result.current.field(one),
        result.current.value(one, "before"),
        result.current.value(one, "after"),
      ]
        .join(" | ")
        .replaceAll("\u00a0", " "),
    );
  };

  it("names the contract an app arrives with", () => {
    localStorage.setItem("rac-locale", "de-DE");
    const app = (version: string, contract?: object) => ({
      manifest: { version },
      active: true,
      ...(contract && { contract }),
    });
    const before = app("1.0.0", { version: "1.0.0", provides: [] });
    const after = app("1.0.0", { version: "1.0.0", provides: ["notes"] });
    const { result } = renderHook(
      () => useValueText("app:notes", before, after, {}),
      { wrapper: LocaleProvider },
    );
    const fields = (from: object, to: object) =>
      changedValues("app:notes", from, to).map(result.current.field);
    expect(fields(before, after)).toEqual([
      "Vertrag der App · Für andere Apps angeboten",
    ]);
  });

  it("puts fields, amounts, countries and choices into words", () => {
    const currencies = { pricingCurrency: "JPY" };
    const before = {
      currencies,
      countries: ["DE"],
      shipping: [{ id: "post", name: "Post", price: 500, taxType: "highest" }],
      taxes: [{ id: "low", rates: { FR: 5.5 } }],
      aiPolicy: { autonomy: { enabled: false, maxChangeBps: 500 } },
    };
    const after = {
      currencies,
      countries: ["DE", "FR"],
      shipping: [
        { id: "post", name: "Post", price: 650, taxType: "proportional" },
      ],
      taxes: [{ id: "low", rates: { FR: 7 } }],
      aiPolicy: { autonomy: { enabled: true, maxChangeBps: 750 } },
    };
    expect(wording("de-DE", before, after)).toEqual([
      "Länder | Deutschland | Deutschland, Frankreich",
      "Versandarten · Post · Preis | 500 ¥ | 650 ¥",
      "Versandarten · Post · Steuer | höchster Satz der Produkte | anteilig nach den Produkten",
      "Steuern · low · Steuersatz · Frankreich | 5,5 % | 7 %",
      "KI-Leitplanken · Autopilot · Eingeschaltet | nein | ja",
      "KI-Leitplanken · Autopilot · Größte Preisänderung | 5 % | 7,5 %",
    ]);
    expect(wording("es-ES", before, after)[0]).toBe(
      "Países | Alemania | Alemania, Francia",
    );
    // English writes a percentage without a space, a basis point is a hundredth of one.
    expect(
      wording("en-GB", before, after).filter((line) => line.includes("%")),
    ).toEqual([
      "Taxes · low · Tax rate · France | 5.5% | 7%",
      "AI boundaries · Autopilot · Largest price change | 5% | 7.5%",
    ]);
  });
});
