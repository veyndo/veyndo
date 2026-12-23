/** Keeps a second cart beside the open one. What the shop only sells in an order of its own starts that second cart, and the cart the shopper had waits until it is taken up again. */
import { useEffect, useRef, useState } from "react";
import { shopApi, type Cart } from "../../shared/api/shop-api";
import { ORDERED_ALONE } from "../../shared/i18n/offer-errors-i18n";
import { newStorefrontCart } from "./cart-commands";

/** Puts what the shopper chose in this cart. */
export type Take = (cart: Cart) => Promise<Cart>;
type Question = {
  take: Take;
  /** Where the question is shown: in front of the dialog the shopper works in. */
  host?: Element;
  resolve: (cart: Cart) => void;
  dismiss: () => void;
};
const LIMIT = 5;

export const orderedAlone = (error: unknown) =>
  (error as { diagnostic?: string } | undefined)?.diagnostic === ORDERED_ALONE;
const holdsItems = (cart?: Cart): cart is Cart =>
  cart?.status === "open" && cart.lineItems.length > 0;

function readTokens(key: string): string[] {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(key) ?? "[]");
    return Array.isArray(kept)
      ? kept.filter((token) => typeof token === "string")
      : [];
  } catch {
    return [];
  }
}

export function useSeparateOrder({
  cart,
  save,
  cartKey,
  session,
  locale,
}: {
  cart?: Cart;
  save: (cart: Cart) => void;
  cartKey: string;
  session: string;
  locale: string;
}) {
  const key = `${cartKey}:waiting`;
  const [question, show] = useState<Question>();
  const asked = useRef<Question>(undefined);
  const ask = (next?: Question) => {
    asked.current = next;
    show(next);
  };
  const [waiting, setWaiting] = useState<Cart[]>([]);
  const current = useRef(cart);
  current.current = cart;
  const keep = (carts: Cart[]) => {
    const kept = carts.slice(0, LIMIT);
    if (kept.length)
      localStorage.setItem(key, JSON.stringify(kept.map((c) => c.token)));
    else localStorage.removeItem(key);
    setWaiting(kept);
  };
  /** The waiting carts as the shop has them now; one that was ordered, emptied or has ended is forgotten. */
  const read = async () => {
    const found = await Promise.all(
      readTokens(key).map((token) =>
        shopApi<Cart>("/store-api/checkout/cart", undefined, token).catch(
          () => undefined,
        ),
      ),
    );
    return found.filter(holdsItems);
  };
  useEffect(() => {
    if (!readTokens(key).length) return setWaiting([]);
    let active = true;
    void read().then((carts) => active && keep(carts));
    return () => {
      active = false;
    };
  }, [key, locale]);
  /** Opens `next`; the cart that was open waits if there is something in it. */
  const change = (next: Cart) => {
    const before = current.current;
    const others = waiting.filter((c) => c.token !== next.token);
    keep(holdsItems(before) ? [before, ...others] : others);
    save(next);
  };
  return {
    question: question && { host: question.host, dismiss: question.dismiss },
    waiting,
    /** Runs an addition to the open cart. When the shop only sells it in an order of its own, the shopper decides: a second cart takes it, which the answer says, or the refusal stands. */
    async add(first: () => Promise<unknown>, take: Take): Promise<boolean> {
      try {
        await first();
        return false;
      } catch (error) {
        if (!orderedAlone(error)) throw error;
        asked.current?.dismiss();
        await new Promise<Cart>((resolve, reject) => {
          const open = document.querySelectorAll("dialog[open]");
          ask({
            take,
            host: open[open.length - 1],
            resolve,
            dismiss: () => {
              ask();
              reject(error as Error);
            },
          });
        });
        return true;
      }
    },
    /** The shopper starts the second order. Nothing changes unless the new cart took what was chosen. */
    async start() {
      const chosen = asked.current;
      if (!chosen) return;
      const opened = await newStorefrontCart(session, current.current?.token);
      const next = await chosen.take(opened);
      change(next);
      ask();
      chosen.resolve(next);
    },
    open: change,
    /** The cart after an order or a cart that ended: one that waits, else a new one. */
    async next(previousToken?: string) {
      const [first, ...others] = await read();
      keep(others);
      return first ?? newStorefrontCart(session, previousToken);
    },
  };
}
export type SeparateOrder = ReturnType<typeof useSeparateOrder>;
