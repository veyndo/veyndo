/** A new product starts in the main language of its shop, whatever that is, and keeps what was typed before the shop answered. */
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import ProductEditor from "../../../components/catalog/ui/admin/catalog/ProductEditor";
import {
  draftForShop,
  homeKey,
  newDraft,
  productSavePayload,
  translationKeys,
} from "../../../components/catalog/ui/admin/catalog/catalog-model";
vi.mock("../../src/shared/apps/AppSurfaces", async (original) => ({
  ...(await original<typeof import("../../src/shared/apps/AppSurfaces")>()),
  AppSurfaceSlot: () => null,
}));
const blank = { name: "", description: "" };
const inherits = { name: null, description: null };
const four = ["en-GB", "de-DE", "es-ES", "fr-FR"];

/** The editor of a new product in a shop that answers when `answer` is called. */
function open(shop: { mainLocale: string; locales: string[] }) {
  let answer = () => {};
  const settings = new Promise((resolve) => {
    answer = () =>
      resolve({ data: { ...shop, currencies: { baseCurrency: "CHF" } } });
  });
  const request = vi.fn(async (_path: string, body?: any, method?: string) =>
    method === "POST"
      ? { id: "created", revision: 1, sent: body }
      : _path === "/api/merchant/commerce"
        ? settings
        : {},
  );
  const created = vi.fn();
  render(
    <LocaleProvider>
      <ProductEditor
        id=""
        request={request as any}
        categories={[]}
        onBack={vi.fn()}
        onCreated={created}
      />
    </LocaleProvider>,
  );
  const sent = () =>
    request.mock.calls.find((args) => args[2] === "POST")?.[1] as any;
  return {
    created,
    sent,
    answer: () =>
      act(async () => {
        answer();
        await settings;
      }),
  };
}

it("creates the first product of a shop whose main language is German without an empty English name", async () => {
  const user = userEvent.setup();
  const shop = open({ mainLocale: "de-DE", locales: four });
  await shop.answer();
  await user.selectOptions(screen.getByLabelText("Content language"), "de");
  await user.type(screen.getByLabelText("Name"), "Leinenhemd");
  await user.type(screen.getByLabelText("Product number"), "LIN-1");
  await user.click(screen.getByRole("button", { name: "Save product" }));
  await waitFor(() => expect(shop.created).toHaveBeenCalledWith("created"));
  expect(shop.sent().translations).toEqual({
    en: inherits,
    de: { name: "Leinenhemd", description: "" },
    es: inherits,
    fr: inherits,
  });
  expect(shop.sent().extra.priceCurrency).toBe("CHF");
});

it("is not dirty when nothing was typed before or after the shop answered", async () => {
  const shop = open({ mainLocale: "de-DE", locales: four });
  await shop.answer();
  expect(screen.getByRole("button", { name: "Save product" })).toBeDisabled();
});

it("keeps what a merchant typed before the shop answered", async () => {
  const user = userEvent.setup();
  const shop = open({ mainLocale: "de-DE", locales: four });
  await user.type(screen.getByLabelText("Name"), "Linen shirt");
  await user.selectOptions(screen.getByLabelText("Content language"), "de");
  await user.type(screen.getByLabelText("Name"), "Leinenhemd");
  await user.type(screen.getByLabelText("Product number"), "LIN-1");
  await shop.answer();
  expect(screen.getByLabelText("Name")).toHaveValue("Leinenhemd");
  await user.click(screen.getByRole("button", { name: "Save product" }));
  await waitFor(() => expect(shop.created).toHaveBeenCalled());
  expect(shop.sent().translations).toMatchObject({
    en: { name: "Linen shirt", description: null },
    de: { name: "Leinenhemd", description: "" },
    es: inherits,
    fr: inherits,
  });
});

it("shows and saves early text of a language the shop sells in two regions under the main one", async () => {
  const user = userEvent.setup();
  const shop = open({
    mainLocale: "de-AT",
    locales: ["en-GB", "de-DE", "de-AT"],
  });
  await user.selectOptions(screen.getByLabelText("Content language"), "de");
  await user.type(screen.getByLabelText("Name"), "Leinenhemd");
  await user.type(screen.getByLabelText("Product number"), "LIN-1");
  await shop.answer();
  expect(screen.getByLabelText("Content language")).toHaveValue("de-AT");
  expect(screen.getByLabelText("Name")).toHaveValue("Leinenhemd");
  await user.click(screen.getByRole("button", { name: "Save product" }));
  await waitFor(() => expect(shop.created).toHaveBeenCalled());
  expect(shop.sent().translations).toEqual({
    en: inherits,
    "de-DE": inherits,
    "de-AT": { name: "Leinenhemd", description: "" },
  });
});

it("settles an untouched draft on the main language of any shop", () => {
  const settled = (mainLocale: string, locales: string[]) =>
    draftForShop(newDraft(), { mainLocale, locales }).translations;
  expect(settled("en-GB", four)).toEqual({
    en: blank,
    de: inherits,
    es: inherits,
    fr: inherits,
  });
  expect(settled("de-DE", four)).toEqual({
    en: inherits,
    de: blank,
    es: inherits,
    fr: inherits,
  });
  // A fifth language can be the main one, and English need not be sold in at all.
  expect(settled("it-IT", [...four, "it-IT"])).toEqual({
    en: inherits,
    de: inherits,
    es: inherits,
    fr: inherits,
    it: blank,
  });
  expect(settled("ja-JP", ["ja-JP"])).toEqual({ ja: blank });
  // Two regions of one language are kept under their full locales, English as well.
  expect(settled("en-US", ["en-GB", "en-US", "de-DE"])).toEqual({
    "en-GB": inherits,
    "en-US": blank,
    de: inherits,
  });
});

it("moves early text of a language the shop does not have to the main language and never over text that is there", () => {
  const draft = newDraft();
  draft.translations.fr = { name: "Chemise", description: "Lin" };
  const shop = { mainLocale: "de-DE", locales: ["de-DE", "en-GB"] };
  expect(draftForShop(draft, shop).translations).toEqual({
    de: { name: "Chemise", description: "Lin" },
    en: inherits,
  });
  draft.translations.de = { name: "Leinenhemd", description: null };
  expect(draftForShop(draft, shop).translations).toEqual({
    de: { name: "Leinenhemd", description: "Lin" },
    en: inherits,
  });
});

it("takes early search texts, details, rich content, image and compliance texts along", () => {
  const draft = newDraft();
  const rich = [{ type: "paragraph", text: "Lang" }];
  draft.extra = {
    ...draft.extra,
    seo: { "de-DE": { title: "Hemd" }, "en-GB": { title: "Shirt" } },
    specifications: { "de-DE": { Stoff: "Leinen" } },
    richDescription: { "de-DE": rich },
    compliance: { sector: "textiles", fibres: { de: "100 % Leinen" } },
  };
  draft.commerce.media = [
    { id: "a", url: "/a.webp", alt: { de: "Hemd", en: "Shirt" } },
  ];
  const austrian = draftForShop(draft, {
    mainLocale: "de-AT",
    locales: ["de-AT", "en-GB"],
  });
  expect(austrian.extra).toMatchObject({
    seo: { "de-AT": { title: "Hemd" }, "en-GB": { title: "Shirt" } },
    specifications: { "de-AT": { Stoff: "Leinen" } },
    richDescription: { "de-AT": rich },
    compliance: { sector: "textiles", fibres: { de: "100 % Leinen" } },
  });
  expect(austrian.extra.seo).not.toHaveProperty("de-DE");
  const both = draftForShop(draft, {
    mainLocale: "de-DE",
    locales: ["de-DE", "de-AT"],
  });
  // English is not sold here: its title gives way to the German one, and no key stays that the server refuses.
  expect(both.extra.seo).toEqual({ "de-DE": { title: "Hemd" } });
  expect(both.extra.compliance.fibres).toEqual({ "de-DE": "100 % Leinen" });
  expect(both.commerce.media[0].alt).toEqual({ "de-DE": "Hemd" });
});

it("settling a draft twice changes nothing", () => {
  const shop = { mainLocale: "de-DE", locales: ["de-DE", "de-AT", "en-GB"] };
  const once = draftForShop(newDraft(), shop);
  expect(draftForShop(once, shop)).toEqual(once);
  expect(productSavePayload(once, "").translations["de-DE"]).toEqual(blank);
});

it("names the key of every locale and the home of a language", () => {
  expect(translationKeys(["en-GB", "de-DE", "de-AT", "it-IT"])).toEqual([
    "en",
    "de-DE",
    "de-AT",
    "it",
  ]);
  const keys = ["en", "de-DE", "de-AT"];
  expect(homeKey("en", keys, "de-AT")).toBe("en");
  expect(homeKey("de", keys, "de-AT")).toBe("de-AT");
  expect(homeKey("de", keys, "en")).toBe("de-DE");
  expect(homeKey("fr", keys, "de-AT")).toBe("de-AT");
});
