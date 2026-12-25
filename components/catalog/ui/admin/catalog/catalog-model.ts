/** Editable native product aggregate and defaults shared by creation, detail and variant workflows. */
export const languages = ["en", "de", "fr", "es"] as const;
export type ProductDraft = {
  id?: string;
  mainLocale?: string;
  availableLocales?: string[];
  channels?: { id: string; data: any; visible: boolean }[];
  revision: number;
  contentRevision?: number;
  translations: Record<
    string,
    { name: string | null; description: string | null }
  >;
  extra: any;
  commerce: any;
  catalog: {
    active: boolean;
    productNumber: string;
    categoryIds: string[];
    salesChannelIds?: string[];
    parentId: string | null;
    options: Record<string, string>;
  };
};
export type Category = {
  id: string;
  parentId: string | null;
  position: number;
  revision: number;
  data: {
    active: boolean;
    displayNestedProducts?: boolean;
    visible: boolean;
    type: string;
    url?: string;
    graphQuery?: {
      nodeType:
        | "intent"
        | "problem"
        | "occasion"
        | "audience"
        | "material"
        | "property";
      minimumConfidence: number;
      text: Record<string, string | null | undefined>;
    } | null;
    translations: Record<
      string,
      { name: string | null; description?: string | null; slug?: string | null }
    >;
  };
};
/** What the product editor has to know of a shop before a product can be created in it. */
export type ShopLanguages = {
  mainLocale: string;
  locales: string[];
  currencies?: { baseCurrency?: string };
};
const language = (key: string) => key.split("-")[0];
/** The key each enabled locale has in the texts of a product: its language, or the full locale where two regions share one. */
export function translationKeys(locales: string[]): string[] {
  return locales.map((locale) =>
    locales.filter((other) => language(other) === language(locale)).length === 1
      ? language(locale)
      : locale,
  );
}
/** Where text of a language belongs among the keys of a shop: its own key, another region of the language (the main one first), else the main language. */
export function homeKey(key: string, keys: string[], main: string): string {
  if (keys.includes(key)) return key;
  return (
    [main, ...keys].find((other) => language(other) === language(key)) ?? main
  );
}
/** A new product before its shop answers which languages it has. */
export function newDraft(): ProductDraft {
  return {
    revision: 0,
    mainLocale: "en-GB",
    availableLocales: ["en-GB", "de-DE", "fr-FR", "es-ES"],
    translations: Object.fromEntries(
      languages.map((l) => [
        l,
        { name: l === "en" ? "" : null, description: l === "en" ? "" : null },
      ]),
    ),
    extra: {
      seo: {},
      specifications: {},
      crossSelling: [],
      shippingFree: false,
      digital: false,
      richDescription: {},
      identity: {},
      automation: {},
    },
    commerce: {
      price: 0,
      taxRate: 19,
      stock: 0,
      minPurchase: 1,
      purchaseSteps: 1,
      maxPurchase: null,
      deliveryDays: 2,
      listPrice: null,
      regulationPrice: null,
      referencePrice: null,
      advancedPrices: [],
      media: [],
      properties: {},
    },
    catalog: {
      active: false,
      productNumber: "",
      categoryIds: [],
      parentId: null,
      options: {},
    },
  };
}
type Texts = Record<string, unknown>;
/** Moves what stands under a language the shop does not have to the key `home` names. What already stands there stays; it only takes over what it lacks. */
function rehome(map: Texts | undefined, home: (key: string) => string): Texts {
  const entries = Object.entries(map ?? {});
  const result = Object.fromEntries(
    entries.filter(([key]) => home(key) === key),
  );
  for (const [key, moved] of entries) {
    const to = home(key),
      there = result[to];
    if (to === key) continue;
    if (there == null || there === "") result[to] = moved;
    else if (typeof there === "object" && !Array.isArray(there))
      result[to] = {
        ...(moved as object),
        ...Object.fromEntries(
          Object.entries(there).filter(([, value]) => value != null),
        ),
      };
  }
  return result;
}
/**
 * Settles a new draft on the languages and the currency of its shop: the main language starts with empty texts, every
 * other one inherits. What was written before the shop answered stays in its language; where the shop does not have
 * that language, it moves to the main one.
 */
export function draftForShop(
  draft: ProductDraft,
  { mainLocale, locales, currencies }: ShopLanguages,
): ProductDraft {
  const keys = translationKeys(locales);
  const main = keys[locales.indexOf(mainLocale)] ?? keys[0];
  // Some fields of a product are kept under short keys, others under full locales.
  const home = (key: string) =>
    key.includes("-")
      ? homeKey(key, locales, mainLocale)
      : homeKey(key, keys, main);
  const { extra, commerce } = draft;
  // The blanks the draft started with state nothing, and an empty name never does.
  const assumed = homeKey(
    draft.mainLocale ?? mainLocale,
    Object.keys(draft.translations),
    main,
  );
  const written = rehome(
    Object.fromEntries(
      Object.entries(draft.translations).map(([key, text]) => [
        key,
        {
          name: text.name || null,
          description:
            key === assumed ? text.description || null : text.description,
        },
      ]),
    ),
    (key) => homeKey(key, keys, main),
  ) as ProductDraft["translations"];
  return {
    ...draft,
    mainLocale,
    availableLocales: locales,
    translations: Object.fromEntries(
      keys.map((key) => {
        const blank = key === main ? "" : null;
        return [
          key,
          {
            name: written[key]?.name ?? blank,
            description: written[key]?.description ?? blank,
          },
        ];
      }),
    ),
    extra: {
      ...extra,
      priceCurrency: extra.priceCurrency ?? currencies?.baseCurrency ?? "EUR",
      seo: rehome(extra.seo, home),
      specifications: rehome(extra.specifications, home),
      richDescription: rehome(extra.richDescription, home),
      ...(extra.compliance && {
        compliance: Object.fromEntries(
          Object.entries(extra.compliance).map(([field, value]) => [
            field,
            value && typeof value === "object"
              ? rehome(value as Texts, home)
              : value,
          ]),
        ),
      }),
    },
    commerce: {
      ...commerce,
      media: commerce.media.map((image: { alt?: Texts; caption?: Texts }) => ({
        ...image,
        ...(image.alt && { alt: rehome(image.alt, home) }),
        ...(image.caption && { caption: rehome(image.caption, home) }),
      })),
    },
  };
}
export function hydrateDraft(v: any): ProductDraft {
  const defaults = newDraft();
  return {
    ...defaults,
    ...v,
    translations: Object.fromEntries(
      translationKeys(v.availableLocales ?? defaults.availableLocales!).map(
        (key) => [
          key,
          v.translations?.[key] ?? { name: null, description: null },
        ],
      ),
    ),
    extra: { ...defaults.extra, ...v.extra },
    catalog: { ...defaults.catalog, ...v.catalog },
    commerce: { ...defaults.commerce, ...v.commerce },
  };
}
/** Omitting untouched stock permits content CAS without ever replaying a purchased quantity. */
export function productSavePayload(draft: ProductDraft, baseline: string) {
  const {
    id: _id,
    channels: _channels,
    mainLocale: _mainLocale,
    availableLocales: _availableLocales,
    ...payload
  } = draft;
  const commerce = { ...payload.commerce };
  if (
    draft.id &&
    draft.contentRevision !== undefined &&
    commerce.stock === JSON.parse(baseline || "{}").commerce?.stock
  ) {
    delete commerce.stock;
  }
  return { ...payload, commerce };
}
export function categoryDepth(
  category: Category,
  categories: Category[],
): number {
  const visited = new Set<string>();
  let parent = category.parentId;
  while (parent && !visited.has(parent)) {
    visited.add(parent);
    parent = categories.find((c) => c.id === parent)?.parentId ?? null;
  }
  return visited.size;
}

/** A missing translated name uses the configured main language, including regional and fifth-language shops. */
export function productName(draft: ProductDraft, language: string): string {
  const main = draft.mainLocale ?? "en-GB";
  return (
    draft.translations[language]?.name ??
    draft.translations[language.split("-")[0]]?.name ??
    draft.translations[main]?.name ??
    draft.translations[main.split("-")[0]]?.name ??
    ""
  );
}
