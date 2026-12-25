/** Connects the shared live offers to the shopper's session: the open cart, the signed-in customer and the storefront transport. */
import { useCallback, useMemo, useRef, type ReactNode } from "react";
import { useAppRegistry } from "../../shared/apps/AppSurfaces";
import {
  customerCredential,
  customerSessionGeneration,
} from "../../shared/api/customer-session";
import {
  getContentLocale,
  shopApi,
  type Cart,
} from "../../shared/api/shop-api";
import { somethingTravels } from "../../shared/commerce/arrivals";
import type { OfferCartItemPayload } from "../../shared/commerce/offer-model";
import {
  OfferSession,
  type BuyerEntitlement,
  type CapacityHolds,
} from "../../shared/commerce/offer-session";
import { addToCart as addLines } from "./cart-commands";
import { useStorefront } from "./StorefrontContext";

type Window = Parameters<CapacityHolds["reserve"]>[0];
const HOLD = "alloc:";

/** Where the prices of a shop are taxed: where the cart goes and where its invoice goes. */
const taxedAt = ({ checkout }: Cart) => [
  checkout.country,
  ...[checkout.address, checkout.billingAddress].map(
    (at) => at && [at.country, at.countryStateId, at.postalCode],
  ),
];

export default function StorefrontOffers({
  children,
}: {
  children: ReactNode;
}) {
  const { shopTenant, salesChannel, cart, save, openBag, separate } =
    useStorefront();
  const { request } = useAppRegistry();
  const token = cart?.token;
  /** The token of the shopper's cart; the first offer or reservation opens it. */
  const openCart = useCallback(async () => {
    if (token) return token;
    const opened = await shopApi<Cart>("/store-api/checkout/cart", {
      session: localStorage.getItem("rac-session") || "storefront",
    });
    save(opened);
    return opened.token;
  }, [token, save]);
  /** The times this page reserved, by the ID of the reservation. */
  const held = useRef(new Map<string, Window>()).current;
  const holdsOf = useCallback(
    (token: () => Promise<string>): CapacityHolds => ({
      reserve: async (window) => {
        const hold = await shopApi<{ id: string }>(
          "/store-api/commerce/capacity/reserve",
          window,
          await token(),
        );
        held.set(hold.id, window);
        return hold;
      },
      release: async (id) =>
        shopApi("/store-api/commerce/capacity/release", { id }, await token()),
    }),
    [held],
  );
  const holds = useMemo(() => holdsOf(openCart), [holdsOf, openCart]);
  const { add } = separate;
  const addToCart = useCallback(
    async (items: OfferCartItemPayload[]) => {
      await add(
        async () => save(await addLines({ token: await openCart() }, items)),
        async (other) => {
          // A reserved time belongs to one cart, so it moves with the offer; what the other cart cannot take is free again.
          const there = holdsOf(async () => other.token);
          const taken: string[] = [];
          try {
            const moved: OfferCartItemPayload[] = [];
            for (const item of items) {
              const { subject } = item.offer;
              const before = subject.id.startsWith(HOLD)
                ? subject.id.slice(HOLD.length)
                : "";
              const window = held.get(before);
              if (!window) {
                moved.push(item);
                continue;
              }
              await holds.release(before);
              const { id } = await there.reserve(window);
              taken.push(id);
              const offer = {
                ...item.offer,
                subject: { ...subject, id: HOLD + id },
              };
              moved.push({ ...item, offer });
            }
            return await addLines(other, moved);
          } catch (error) {
            await Promise.allSettled(taken.map(there.release));
            throw error;
          }
        },
      );
      openBag();
    },
    [add, openCart, save, openBag, holds, holdsOf, held],
  );
  const cartId = cart?.id;
  const orderId = cart?.order?.id;
  // The cart token proves the order placed from this cart, so guests see the rights they bought.
  const guestRights = useMemo(
    () =>
      cartId && token
        ? {
            cart: `${cartId}:${orderId ?? ""}`,
            read: async () =>
              (
                await shopApi<{ entitlements?: BuyerEntitlement[] }>(
                  `/store-api/commerce/entitlements/${encodeURIComponent(cartId)}`,
                  undefined,
                  token,
                )
              ).entitlements ?? [],
          }
        : undefined,
    [cartId, orderId, token],
  );
  return (
    <OfferSession
      scope={JSON.stringify([
        shopTenant,
        salesChannel,
        getContentLocale(),
        cart?.price.currency,
        cart && taxedAt(cart),
        // Signing in, out or as somebody else never shows the previous customer's records.
        customerSessionGeneration(shopTenant),
        cart?.customerId,
      ])}
      tenant={shopTenant}
      locale={getContentLocale()}
      request={request}
      buyer={customerCredential(shopTenant) ? "customer" : "guest"}
      addToCart={addToCart}
      goods={
        cart?.status === "open" &&
        cart.lineItems.length > 0 &&
        somethingTravels(cart)
      }
      holds={holds}
      guestRights={guestRights}
    >
      {children}
    </OfferSession>
  );
}
