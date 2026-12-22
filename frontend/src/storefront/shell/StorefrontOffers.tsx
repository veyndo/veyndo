/** Connects the shared live offers to the shopper's session: the open cart, the signed-in customer and the storefront transport. */
import { useCallback, useMemo, type ReactNode } from "react";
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
import type { OfferCartItemPayload } from "../../shared/commerce/offer-model";
import {
  OfferSession,
  type BuyerEntitlement,
} from "../../shared/commerce/offer-session";
import { useStorefront } from "./StorefrontContext";

export default function StorefrontOffers({
  children,
}: {
  children: ReactNode;
}) {
  const { shopTenant, salesChannel, cart, save, openBag } = useStorefront();
  const { request } = useAppRegistry();
  const token = cart?.token;
  const addToCart = useCallback(
    async (items: OfferCartItemPayload[]) => {
      const open =
        token ??
        (
          await shopApi<Cart>("/store-api/checkout/cart", {
            session: localStorage.getItem("rac-session") || "storefront",
          })
        ).token;
      save(
        await shopApi<Cart>(
          "/store-api/checkout/cart/line-item",
          { items },
          open,
        ),
      );
      openBag();
    },
    [token, save, openBag],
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
        // Signing in, out or as somebody else never shows the previous customer's records.
        customerSessionGeneration(shopTenant),
        cart?.customerId,
      ])}
      tenant={shopTenant}
      request={request}
      buyer={customerCredential(shopTenant) ? "customer" : "guest"}
      addToCart={addToCart}
      guestRights={guestRights}
    >
      {children}
    </OfferSession>
  );
}
