/** StorefrontHeader: storefront view composed from the scoped cart/controller. */
import { returnToCollection } from "../../../../components/catalog/ui/storefront/catalog/product-url";
import { commercePage } from "../../../../extensions/apps/site-builder/commerce-layout";
import { usePublishedSite } from "../../../../extensions/apps/site-builder/storefront/PublishedSite";
import { browserSessionCandidate } from "../../shared/api/browser-session";
import { openConsent } from "../../shared/legal/consent-store";
import { StorefrontAppNavigation } from "../../shared/apps/AppSurfaces";
import StorefrontHeaderView from "./StorefrontHeaderView";
import StorefrontCurrency from "./StorefrontCurrency";
import "../../shared/styles/currencies.css";
import StorefrontLanguage from "./StorefrontLanguage";
import "../../shared/styles/apps.css";
import "../../shared/styles/workbench.css";
import "../styles/shop.css";

import { useLocale } from "../../shared/i18n/i18n";
import { OfferPageLinks } from "./OfferSurfacePage";
import { useStorefront } from "./StorefrontContext";
export default function StorefrontHeader() {
  const { locale } = useLocale();
  const {
    company,
    salesChannel,
    busy,
    cart,
    setAccount,
    onMerchant,
    adaptation,
    brand,
    openBag,
    id,
    query,
    setQuery,
  } = useStorefront();
  const { pages } = usePublishedSite();
  return (
    <StorefrontHeaderView
      displayName={brand}
      company={company}
      busy={busy}
      business={cart?.customerGroup === "business"}
      businessDisabled={!cart}
      adaptation={adaptation}
      count={
        cart?.status === "completed"
          ? 0
          : (cart?.lineItems.reduce((n, i) => n + i.quantity, 0) ?? 0)
      }
      collectionLayout={!!commercePage(pages, salesChannel, "category")}
      navigation={
        <>
          <OfferPageLinks locale={locale} />
          <StorefrontAppNavigation />
        </>
      }
      onAccount={() => setAccount("overview")}
      // The way back for somebody of the team; a buyer has nothing to do there.
      onMerchant={browserSessionCandidate() ? onMerchant : undefined}
      onConsent={openConsent}
      onBag={openBag}
      query={query}
      onSearch={(text) => {
        setQuery(text);
        if (id) returnToCollection();
        requestAnimationFrame(() =>
          document.getElementById("collection")?.scrollIntoView(),
        );
      }}
      onBusiness={() => setAccount("business")}
    >
      <StorefrontLanguage />
      <StorefrontCurrency />
    </StorefrontHeaderView>
  );
}
