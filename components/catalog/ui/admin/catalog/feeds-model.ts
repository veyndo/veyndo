/** Feed API shapes as the server returns them, and the editor's draft of a new feed. */
export type Money = { amount: string; currency: string };
export type FeedConfig = {
  country: string;
  currency: string;
  language: string;
  shopUrl: string;
  rules: {
    categories: string[];
    excludeCategories: string[];
    onlyAvailable: boolean;
  };
  mapping: {
    condition: string;
    defaultBrand?: string | null;
    defaultGoogleCategory?: string | null;
    [key: string]: unknown;
  };
  shipping: { service: string; price: string }[];
  seller: {
    name: string;
    privacyPolicy?: string | null;
    termsOfService?: string | null;
    returnPolicy?: string | null;
  };
  schedule: { deltaMinutes: number; fullHours: number; push: boolean };
  enableSearch: boolean;
  enableCheckout: boolean;
};
export type Feed = {
  id: string;
  channelId: string;
  surface: string;
  name: string;
  enabled: boolean;
  config: FeedConfig;
  revision: number;
  status: "building" | "ready";
  lastFullAt?: string | null;
  lastDeltaAt?: string | null;
  lastDiagnosticsAt?: string | null;
  lastError?: string | null;
};
export type Counts = {
  valid: number;
  invalid: number;
  deleted: number;
  mapped: number;
  surfaceErrors: number;
  pendingSuggestions: number;
};
export type FeedSummary = { feed: Feed; fileUrl: string; counts: Counts };
export type Shop = {
  channels: { id: string; name: unknown }[];
  currencies: string[];
  locales: string[];
  surfaces: string[];
};
export type Finding = {
  code: string;
  field?: string;
  severity: string;
  message?: string;
  attribute?: string;
};
export type StoredItem = {
  itemId: string;
  productId: string;
  valid: boolean;
  item: {
    title: string;
    price: Money;
    salePrice?: Money;
    availability: string;
    enableSearch: boolean;
    enableCheckout: boolean;
  };
  errors: Finding[];
  mappedErrors: Finding[];
  issues: Finding[];
};
export type Decision = {
  productId: string;
  included?: boolean | null;
  enableSearch?: boolean | null;
  enableCheckout?: boolean | null;
  attributes: Record<string, string>;
  revision?: number | null;
};
export type Suggestion = {
  productId: string;
  field: string;
  value: string;
  evidence: string;
  source: string;
  status: string;
};
export type Run = {
  id: number;
  kind: string;
  status: string;
  counts: Record<string, number>;
  message?: string | null;
  startedAt: string;
};

/** A new feed for the shop: first channel, currency and language, nothing published until saved. */
export function draftFeed(shop: Shop): Feed {
  return {
    id: "",
    channelId: shop.channels[0]?.id ?? "",
    surface: shop.surfaces[0] ?? "google_merchant",
    name: "",
    enabled: false,
    revision: 0,
    status: "building",
    config: {
      country: "",
      currency: shop.currencies[0] ?? "",
      language: shop.locales[0] ?? "",
      shopUrl: "https://",
      rules: { categories: [], excludeCategories: [], onlyAvailable: false },
      mapping: { condition: "new" },
      shipping: [],
      seller: { name: "" },
      schedule: { deltaMinutes: 15, fullHours: 24, push: false },
      enableSearch: true,
      enableCheckout: false,
    },
  };
}

/** The display name of a sales channel document (a text or a per-language map). */
export function channelName(name: unknown, id: string, locale: string): string {
  if (typeof name === "string" && name) return name;
  if (name && typeof name === "object") {
    const map = name as Record<string, unknown>;
    const value =
      map[locale] ?? map[locale.split("-")[0]] ?? Object.values(map)[0];
    if (typeof value === "string" && value) return value;
  }
  return id;
}

/** Empty optional texts are sent as missing, never as empty values. */
export function cleaned(config: FeedConfig): FeedConfig {
  const blank = (v?: string | null) => (v && v.trim() ? v.trim() : null);
  return {
    ...config,
    country: config.country.trim().toUpperCase(),
    shopUrl: config.shopUrl.trim().replace(/\/+$/, ""),
    mapping: {
      ...config.mapping,
      defaultBrand: blank(config.mapping.defaultBrand),
      defaultGoogleCategory: blank(config.mapping.defaultGoogleCategory),
    },
    seller: {
      ...config.seller,
      privacyPolicy: blank(config.seller.privacyPolicy),
      termsOfService: blank(config.seller.termsOfService),
      returnPolicy: blank(config.seller.returnPolicy),
    },
  };
}
