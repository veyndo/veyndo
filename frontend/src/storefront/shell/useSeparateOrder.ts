/** Keeps a second cart beside the open one. What the shop only sells in an order of its own starts that second cart, and the cart the shopper had waits until it is taken up again. */
import { useEffect, useRef, useState } from "react";
import { shopApi, type Cart } from "../../shared/api/shop-api";
import {
  keepWaiting,
  waitingTokens,
} from "../../shared/commerce/browser-carts";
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
export const orderedAlone = (error: unknown) =>
  (error as { diagnostic?: string } | undefined)?.diagnostic === ORDERED_ALONE;
const holdsItems = (cart?: Cart): cart is Cart =>
  cart?.status === "open" && cart.lineItems.length > 0;

/** A cart as the shop has it now. Undefined for one that was ordered, emptied or has ended; only its token when the shop cannot be asked just now. */
async function read(token: string): Promise<Cart | string | undefined> {
  try {
    const cart = await shopApi<Cart>(
      "/store-api/checkout/cart",
      undefined,
      token,
    );
    return holdsItems(cart) ? cart : undefined;
  } catch (error) {
    return (error as { status?: number }).status === 404 ? undefined : token;
  }
}

/** A cart for the second order. Who buys for a company does so in this one as well. */
async function secondCart(session: string, first?: Cart) {
  const opened = await newStorefrontCart(session, first?.token);
  return first?.b2b
    ? shopApi<Cart>(
        "/store-api/b2b/select",
        {
          unitId: first.b2b.unitId,
          purchaseOrder: first.b2b.purchaseOrder,
          revision: opened.revision,
        },
        opened.token,
      )
    : opened;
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
  const [question, show] = useState<Question>();
  const asked = useRef<Question>(undefined);
  const ask = (next?: Question) => {
    asked.current = next;
    show(next);
  };
  const [waiting, setWaiting] = useState<Cart[]>([]);
  const latest = useRef(waiting);
  latest.current = waiting;
  const current = useRef(cart);
  current.current = cart;
  /** The tokens stay in the browser; the carts among them that the shop could show are offered. */
  const keep = (tokens: string[], carts: Cart[]) => {
    keepWaiting(cartKey, tokens);
    setWaiting(
      tokens.flatMap((token) => carts.find((c) => c.token === token) ?? []),
    );
  };
  /** Asks the shop for the waiting carts and forgets the ones that are over. Tokens that came or went meanwhile are left alone. */
  const refresh = async () => {
    const asked = waitingTokens(cartKey);
    const found = await Promise.all(asked.map(read));
    const over = asked.filter((_, index) => !found[index]);
    const carts = found.filter((cart) => typeof cart === "object");
    return {
      tokens: waitingTokens(cartKey).filter((token) => !over.includes(token)),
      carts,
    };
  };
  // A sign-in gives every cart another token, and a sign-out leaves none.
  useEffect(() => {
    if (!cart || !waitingTokens(cartKey).length) return setWaiting([]);
    let active = true;
    void refresh().then(
      ({ tokens, carts }) =>
        active && keep(tokens, [...carts, ...latest.current]),
    );
    return () => {
      active = false;
    };
  }, [cartKey, locale, cart?.token]);
  /** Opens `next`; the cart that was open waits if there is something in it. */
  const change = (next: Cart) => {
    const before = current.current;
    const others = waitingTokens(cartKey).filter(
      (token) => token !== next.token && token !== before?.token,
    );
    if (holdsItems(before))
      keep([before.token, ...others], [before, ...latest.current]);
    else keep(others, latest.current);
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
      const opened = await secondCart(session, current.current);
      const next = await chosen.take(opened);
      change(next);
      ask();
      chosen.resolve(next);
    },
    open: change,
    /** The cart after an order or a cart that ended: one that waits, else a new one. */
    async next(previousToken?: string) {
      const { tokens, carts } = await refresh();
      const first = carts[0];
      keep(
        tokens.filter((token) => token !== first?.token),
        carts,
      );
      return first ?? newStorefrontCart(session, previousToken);
    },
  };
}
export type SeparateOrder = ReturnType<typeof useSeparateOrder>;
