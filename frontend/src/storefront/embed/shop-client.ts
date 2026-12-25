/** Calls one shop's public API from a page of another origin: anonymous reads and one guest cart, never an account, a cookie or a merchant right. */
import type { Cart } from "../../shared/api/shop-api";
import type { OfferCartItemPayload } from "../../shared/commerce/offer-model";
import type { CapacityHolds } from "../../shared/commerce/offer-session";
import { offerRefusal } from "../../shared/i18n/offer-errors-i18n";

/** What the element shows of the cart; the shop computed every amount. */
export type EmbeddedCart = Pick<
  Cart,
  | "token"
  | "revision"
  | "lineItems"
  | "discounts"
  | "price"
  | "shippingCosts"
  | "requiresShipping"
  | "deliveries"
>;

export type EmbeddedShop = {
  /** Where the shop answers, for example `https://shop.example`. */
  origin: string;
  tenant: string;
  /** The sales channel; without one the shop's default answers. */
  channel: string;
  /** The language of the page around the element, for example `de`. */
  locale: string;
};

/** An `http(s)` origin without path, or nothing. */
export function shopOrigin(value: string): string | undefined {
  try {
    const url = new URL(value);
    return /^https?:$/.test(url.protocol) &&
      url.pathname === "/" &&
      !url.search &&
      !url.hash &&
      !url.username
      ? url.origin
      : undefined;
  } catch {
    return undefined;
  }
}

type ShopLanguages = { availableLocales?: string[]; mainLocale?: string };
/** The shop's own language for a page's: the same one, else the same language of another region, else its main language. */
export function shopLanguage(
  wanted: string,
  { availableLocales = [], mainLocale }: ShopLanguages,
): string | undefined {
  const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();
  const language = (locale: string) => locale.split(/[-_]/)[0];
  return (
    availableLocales.find((locale) => same(locale, wanted)) ??
    availableLocales.find((l) => same(language(l), language(wanted))) ??
    mainLocale
  );
}

export function embeddedShop({
  origin,
  tenant,
  channel,
  locale,
}: EmbeddedShop) {
  let opened: Promise<string> | undefined;
  let spoken: Promise<string | undefined> | undefined;
  const call = async (
    path: string,
    language: string | undefined,
    body?: unknown,
    token?: string,
  ): Promise<unknown> => {
    const answer = await fetch(origin + path, {
      method: body === undefined ? "GET" : "POST",
      headers: {
        "content-type": "application/json",
        "x-tenant": tenant,
        ...(language ? { "x-commerce-locale": language } : {}),
        ...(channel ? { "sw-sales-channel-id": channel } : {}),
        ...(token ? { "sw-context-token": token } : {}),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
      credentials: "omit",
    });
    const value = await answer.json().catch(() => null);
    if (!answer.ok)
      throw Error(
        offerRefusal(value?.errors?.[0] ?? {}, locale) ??
          `HTTP ${answer.status}`,
      );
    return value;
  };
  /** The shop refuses a language it does not speak, so it is asked once which ones it does. */
  const language = () => {
    spoken ??= call("/store-api/context", undefined).then((context) =>
      shopLanguage(locale, context as ShopLanguages),
    );
    spoken.catch(() => (spoken = undefined));
    return spoken;
  };
  const send = async (path: string, body?: unknown, token?: string) =>
    call(path, await language(), body, token);
  /** The token of the guest cart; the first reservation or purchase opens it. */
  const cart = () => {
    opened ??= send("/store-api/checkout/cart", { session: "embed" }).then(
      (made) => (made as EmbeddedCart).token,
    );
    // A cart that did not open is tried again with the next action.
    opened.catch(() => (opened = undefined));
    return opened;
  };
  /** Times are held for the guest cart, so nobody else can give them back or order them. */
  const holds: CapacityHolds = {
    reserve: async (window) =>
      (await send(
        "/store-api/commerce/capacity/reserve",
        window,
        await cart(),
      )) as { id: string },
    release: async (id) =>
      send("/store-api/commerce/capacity/release", { id }, await cart()),
  };
  return {
    request: (path: string, body?: unknown) => send(path, body),
    holds,
    add: async (items: OfferCartItemPayload[]) =>
      (await send(
        "/store-api/checkout/cart/line-item",
        { items },
        await cart(),
      )) as EmbeddedCart,
    /** The address of the shop's own checkout with this cart. It works once, and the cart then belongs to the checkout. */
    checkout: async (revision: number) => {
      const handed = (await send(
        "/store-api/checkout/handoff",
        { revision },
        await cart(),
      )) as { checkoutPath: string };
      opened = undefined;
      return new URL(handed.checkoutPath, origin).href;
    },
    /** The offer in the shop itself, for steps that need the shopper's account. */
    offerPage: (profile: string) =>
      `${origin}/?${new URLSearchParams({
        shop: tenant,
        ...(channel ? { channel } : {}),
      })}#commerce-flow/${encodeURIComponent(profile)}`,
  };
}
