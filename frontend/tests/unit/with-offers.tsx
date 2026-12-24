/** Renders account screens as the shop does: inside the interface language and one session of live offers. */
import { useCallback, type ReactNode } from "react";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import { shopApi } from "../../src/shared/api/shop-api";
import type { RequestFn } from "../../src/shared/api/types";
import { OfferSession } from "../../src/shared/commerce/offer-session";

export default function WithOffers({
  children,
  request,
}: {
  children: ReactNode;
  request?: RequestFn;
}) {
  const read = useCallback<RequestFn>(
    (path, body) => shopApi(path as never, body),
    [],
  );
  return (
    <LocaleProvider>
      <OfferSession
        scope="unit"
        tenant="unit-shop"
        request={request ?? read}
        buyer="customer"
      >
        {children}
      </OfferSession>
    </LocaleProvider>
  );
}
