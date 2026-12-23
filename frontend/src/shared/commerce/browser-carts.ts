/** The carts of this browser in a shop: where the open one and those that wait beside it are kept. A sign-in and a sign-out name the waiting carts, so that they follow the buyer like the open one. */
import { shopApi, type Cart } from "../api/shop-api";
import { shopScope } from "../api/shop-scope";

/** Where the token of the open cart is kept, by shop and sales channel. */
export const cartKeyOf = (tenant: string, channel: string) =>
  channel === "default"
    ? `rac-cart:${tenant}`
    : `rac-cart:${tenant}:${channel}`;
const cartKeyHere = () =>
  cartKeyOf(
    shopScope(),
    new URLSearchParams(location.search).get("channel") ?? "default",
  );
const waitingKey = (cartKey: string) => `${cartKey}:waiting`;

/** How many carts wait at most; the shop takes no more in a sign-in or sign-out. */
const LIMIT = 5;

/** The tokens of the waiting carts, the one put away last first. */
export function waitingTokens(cartKey: string): string[] {
  try {
    const kept: unknown = JSON.parse(
      localStorage.getItem(waitingKey(cartKey)) ?? "[]",
    );
    return Array.isArray(kept)
      ? kept.filter((token) => typeof token === "string")
      : [];
  } catch {
    return [];
  }
}

export function keepWaiting(cartKey: string, tokens: string[]) {
  const kept = tokens.slice(0, LIMIT);
  if (kept.length)
    localStorage.setItem(waitingKey(cartKey), JSON.stringify(kept));
  else localStorage.removeItem(waitingKey(cartKey));
}

/** The waiting carts as a sign-in and a sign-out name them. */
const named = (cartKey: string) => {
  const waitingCarts = waitingTokens(cartKey);
  return waitingCarts.length ? { waitingCarts } : {};
};

/** Signs a customer in. The open cart and the waiting ones get the account and a new token each. */
export async function signIn(email: string, password: string, token: string) {
  const cartKey = cartKeyHere();
  const signed = await shopApi<
    Cart & { customerToken: string; waitingCarts?: string[] }
  >("/store-api/account/login", { email, password, ...named(cartKey) }, token);
  // A server of the release before leaves the waiting carts as they are.
  if (signed.waitingCarts) keepWaiting(cartKey, signed.waitingCarts);
  return signed;
}

/** Signs the customer out. No cart of this browser leads to the customer any more. */
export async function signOut(token?: string) {
  const cartKey = cartKeyHere();
  await shopApi("/store-api/account/logout", named(cartKey), token);
  keepWaiting(cartKey, []);
}
