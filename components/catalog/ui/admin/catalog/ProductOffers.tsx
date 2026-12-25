/** The offers that use the price of a product, and whether customers can also buy it without one of them. The server decides that; the merchant can say otherwise here. */
import { Checkbox } from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { businessModelName } from "../../../../../frontend/src/shared/i18n/business-model-names";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import type { ProductDraft } from "./catalog-model";
import { useProductPricingText } from "./product-pricing-i18n";

/** A product at whose price an offer sells a part. */
type ProductInOffers = {
  id: string;
  offers: string[];
  /** The offers lend it or book a time for it, and none delivers it. */
  timed: boolean;
  /** Whether customers can buy it without an offer. */
  soldAlone: boolean;
};
type OffersOfProducts = {
  offers: { id: string; name: string | null }[];
  /** Left out by a server of the release before. */
  products?: ProductInOffers[];
};

export default function ProductOffers({
  request,
  draft,
  onChange,
}: {
  request: RequestFn;
  draft: ProductDraft;
  onChange: (draft: ProductDraft) => void;
}) {
  const p = useProductPricingText();
  const { locale } = useLocale();
  const { data } = useRead<OffersOfProducts>(
    request,
    "/api/merchant/commerce/offers",
    { enabled: !!draft.id },
  );
  const used = data?.products?.find(({ id }) => id === draft.id);
  if (!data || !used) return null;
  const names = used.offers.map((id) => {
    const model = id.replace(/^offer:/, "").replace(/@.*$/, "");
    return (
      data.offers.find((offer) => offer.id === id)?.name ??
      businessModelName(model, locale) ??
      model
    );
  });
  return (
    <fieldset className="product-pricing-section">
      <legend>{p("offers")}</legend>
      <p>
        {p("offersUse").replace("{offers}", [...new Set(names)].join(", "))}
        {used.timed && ` ${p("offersTimed")}`}
      </p>
      <Checkbox
        label={p("soldAlone")}
        checked={draft.extra.soldAlone ?? used.soldAlone}
        onChange={(event) =>
          onChange({
            ...draft,
            extra: { ...draft.extra, soldAlone: event.target.checked },
          })
        }
      />
    </fieldset>
  );
}
