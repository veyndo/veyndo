/** Calls one shop's public API from a page of another origin: anonymous reads and one guest cart, never an account, a cookie or a merchant right. */
import type { Cart } from "../../shared/api/shop-api";
import type { OfferCartItemPayload } from "../../shared/commerce/offer-model";

/** What the element shows of the cart; the shop computed every amount. */
export type EmbeddedCart = Pick<
  Cart,
  "token" | "revision" | "lineItems" | "discounts" | "price" | "shippingCosts"
>;

export type EmbeddedShop = {
  /** Where the shop answers, for example `https://shop.example`. */
  origin: string;
  tenant: string;
  /** The sales channel; without one the shop's default answers. */
  channel: string;
  locale: string;
};

const RESERVE = "/store-api/commerce/capacity/reserve";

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

export function embeddedShop({
  origin,
  tenant,
  channel,
  locale,
}: EmbeddedShop) {
  let opened: Promise<string> | undefined;
  const send = async (
    path: string,
    body?: unknown,
    token?: string,
  ): Promise<unknown> => {
    const answer = await fetch(origin + path, {
      method: body === undefined ? "GET" : "POST",
      headers: {
        "content-type": "application/json",
        "x-tenant": tenant,
        "x-commerce-locale": locale,
        ...(channel ? { "sw-sales-channel-id": channel } : {}),
        ...(token ? { "sw-context-token": token } : {}),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
      credentials: "omit",
    });
    const value = await answer.json().catch(() => null);
    if (!answer.ok)
      throw Error(value?.errors?.[0]?.detail ?? `HTTP ${answer.status}`);
    return value;
  };
  /** The token of the guest cart; the first reservation or purchase opens it. */
  const cart = () => {
    opened ??= send("/store-api/checkout/cart", { session: "embed" }).then(
      (made) => (made as EmbeddedCart).token,
    );
    // A cart that did not open is tried again with the next action.
    opened.catch(() => (opened = undefined));
    return opened;
  };
  const request = async (path: string, body?: unknown) =>
    send(path, body, path === RESERVE ? await cart() : undefined);
  return {
    request,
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
