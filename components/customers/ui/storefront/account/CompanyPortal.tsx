/** The company portal: purchasing with its approvals, the shop's offers bought for the chosen unit, and the rentals, times, access and contracts of the units whose orders the employee sees. */
import { useState } from "react";
import CommerceLayout from "../../../../../extensions/apps/site-builder/storefront/CommerceLayout";
import type { Cart } from "../../../../../frontend/src/shared/api/shop-api";
import type { CompanyContext } from "../../../../../frontend/src/shared/b2b/types";
import OfferDirectory from "../../../../../frontend/src/shared/commerce/OfferDirectory";
import {
  RecordReader,
  useOfferModels,
} from "../../../../../frontend/src/shared/commerce/offer-session";
import { surfaceOffers } from "../../../../../frontend/src/shared/commerce/surfaces";
import { useB2BText } from "../../../../../frontend/src/shared/i18n/b2b-i18n";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useRecordParts } from "./AccountCommerce";
import CompanyPurchasing from "./CompanyPurchasing";

type Props = {
  cart?: Cart;
  onCart: (cart: Cart) => void;
  customerId: string;
  busy: boolean;
  run: (task: () => Promise<void>) => Promise<void>;
};

/** The offers are bought for a unit, so the cart has to be that unit's first. */
function CompanyOffers({
  cart,
  context,
}: {
  cart?: Cart;
  context?: CompanyContext;
}) {
  const b = useB2BText();
  const { locale } = useLocale();
  const { models = [] } = useOfferModels();
  if (
    !context?.member.permissions.includes("buy") ||
    !surfaceOffers("company", models).length
  )
    return null;
  if (cart?.b2b?.unitId !== context.id)
    return (
      <section className="b2b-account" aria-label={b("companyOffers")}>
        <h2>{b("companyOffers")}</h2>
        <p>{b("companyOffersUnit")}</p>
      </section>
    );
  return (
    <OfferDirectory
      surface="company"
      locale={locale}
      heading={b("companyOffers")}
    />
  );
}

function Sections({
  context,
  onContext,
  ...props
}: Props & {
  context?: CompanyContext;
  onContext: (context?: CompanyContext) => void;
}) {
  const parts = useRecordParts("company");
  return (
    <CommerceLayout
      kind="company"
      sections={{
        purchasing: <CompanyPurchasing {...props} onContext={onContext} />,
        offers: <CompanyOffers cart={props.cart} context={context} />,
      }}
      parts={context ? parts : []}
    />
  );
}

export default function CompanyPortal({
  onAdded,
  ...props
}: Props & { onAdded: () => void }) {
  const [context, setContext] = useState<CompanyContext>();
  return (
    <RecordReader company={context?.companyId} onAdded={onAdded}>
      <Sections {...props} context={context} onContext={setContext} />
    </RecordReader>
  );
}
