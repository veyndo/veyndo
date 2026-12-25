/** The booking page and the marketplace of the shop: the published offers with a time to book, or carried out with partners, in the page document the shop designed for them. The menu names them beside the page of all offers. */
import CommerceLayout from "../../../../extensions/apps/site-builder/storefront/CommerceLayout";
import { storefrontText } from "../../kit/storefront";
import OfferDirectory from "../../shared/commerce/OfferDirectory";
import { useOfferModels } from "../../shared/commerce/offer-session";
import { publishedOffers, surfaceOffers } from "../../shared/commerce/surfaces";
import { useStorefront } from "./StorefrontContext";

export const offerPages = ["booking", "marketplace"] as const;
export type OfferPage = (typeof offerPages)[number];

/** The page and offer an address names, such as `#booking/studio-day`. */
export function offerRoute(path: string) {
  const [, name, offer = ""] = /^#([a-z]+)(?:\/(.*))?$/.exec(path) ?? [];
  const page = offerPages.find((candidate) => candidate === name);
  if (!page) return;
  try {
    return { page, offer: decodeURIComponent(offer) };
  } catch {
    return { page, offer: "" };
  }
}

export default function OfferSurfacePage({
  page,
  offer,
  locale,
}: {
  page: OfferPage;
  offer: string;
  locale: string;
}) {
  const { products } = useStorefront();
  const t = storefrontText(locale);
  return (
    <main className="shop-content" aria-label={t(page)}>
      <CommerceLayout
        kind={page}
        sections={{
          offers: (
            <OfferDirectory
              surface={page}
              locale={locale}
              products={products}
              heading={t(page === "booking" ? "offers" : page)}
              chosen={offer}
              onChoose={(id) => {
                location.hash = `#${page}/${encodeURIComponent(id)}`;
              }}
            />
          ),
        }}
      />
    </main>
  );
}

/** Links to the pages the published offers have a use for: all of them, and the ones to book where that is not the same list. */
export function OfferPageLinks({ locale }: { locale: string }) {
  const t = storefrontText(locale);
  const { models = [] } = useOfferModels();
  const all = publishedOffers(models).length;
  const pages = offerPages.filter((page) => {
    const offers = surfaceOffers(page, models).length;
    return offers > 0 && (page !== "booking" || offers < all);
  });
  return (
    <>
      {all > 0 && <a href="#commerce-flow">{t("offers")}</a>}
      {pages.map((page) => (
        <a key={page} href={`#${page}`}>
          {t(page)}
        </a>
      ))}
    </>
  );
}
