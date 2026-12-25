/** The published offers a cashier sells: the shared offer with its times and access rights, held for and added to the open sale of the register. */
import { useMemo, type ReactNode } from "react";
import {
  forApps,
  type ApiRequestFn,
  type RequestFn,
} from "../../../../../frontend/src/shared/api/types";
import OfferDirectory from "../../../../../frontend/src/shared/commerce/OfferDirectory";
import {
  OfferSession,
  type CapacityHolds,
} from "../../../../../frontend/src/shared/commerce/offer-session";
import type { useRegister } from "./useRegister";
import { usePosText } from "./pos-i18n";

/** Offers, products and prices as this register sells them. Everything below shares them. */
export function CounterOffers({
  register: r,
  request,
  workspace,
  channel,
  locale,
  children,
}: {
  register: ReturnType<typeof useRegister>;
  request: ApiRequestFn;
  workspace: string;
  channel: string;
  locale: string;
  children: ReactNode;
}) {
  const cart = r.cart!;
  const { command } = r;
  const { id, token } = cart;
  const read = useMemo<RequestFn>(
    () => (path, body, method, options) => {
      if (path !== "/store-api/product")
        // The offers belong to the shop; a register's channel answers only cashier operations.
        return forApps(request)(path, body, method, { locale, ...options });
      // The register's own catalogue answers in the currency and customer group of the open sale.
      const wanted = (body ?? {}) as { ids?: string[]; search?: string };
      return command("catalog", {
        cartToken: token,
        ...(wanted.ids
          ? { productIds: wanted.ids }
          : { query: wanted.search ?? "" }),
      });
    },
    [request, command, locale, token],
  );
  const holds = useMemo<CapacityHolds>(
    () => ({
      reserve: (window) =>
        request("/api/merchant/commerce/capacity/reserve", {
          ...window,
          cartId: id,
        }),
      release: (hold) =>
        request("/api/merchant/commerce/capacity/release", { id: hold }),
    }),
    [request, id],
  );
  return (
    <OfferSession
      key={id}
      scope={JSON.stringify([
        "counter",
        workspace,
        channel,
        locale,
        cart.price.currency,
        cart.customerGroup,
        id,
      ])}
      tenant={workspace}
      locale={locale}
      request={read}
      buyer="counter"
      addToCart={r.sell}
      holds={holds}
    >
      {children}
    </OfferSession>
  );
}

/** A shop without published offers sells only the goods of its catalogue; offers that could not be read are reported. */
export default function RegisterOffers({ locale }: { locale: string }) {
  const t = usePosText();
  return (
    <OfferDirectory
      surface="counter"
      locale={locale}
      heading={t("offers")}
      optional
    />
  );
}
