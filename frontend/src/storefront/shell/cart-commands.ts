/** Opens a cart; the capability of the one before carries its consent forward and stays valid for its order. */
import { shopApi, type Cart } from "../../shared/api/shop-api";

export function newStorefrontCart(session: string, previousToken?: string) {
  return shopApi<Cart>("/store-api/checkout/cart", { session }, previousToken);
}

/** Adds lines to a cart: a product by itself, or every part of an offer. */
export const addToCart = (cart: { token: string }, items: unknown[]) =>
  shopApi<Cart>("/store-api/checkout/cart/line-item", { items }, cart.token);
