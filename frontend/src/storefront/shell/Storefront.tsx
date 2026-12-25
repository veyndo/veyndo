/** Storefront composition root: cart context, routes, customer account and checkout. */
import { forApps } from "../../shared/api/types";
import {
  checkoutParent,
  returnFromCheckout,
} from "../../../../components/checkout/ui/storefront/checkout/embedded-checkout";
import { CurrencyContext } from "../../shared/i18n/i18n";
import { shopApi, type Cart } from "../../shared/api/shop-api";
import {
  AppSurfaceProvider,
  AppSurfaceSlot,
  StorefrontAppPage,
} from "../../shared/apps/AppSurfaces";
import "../../shared/styles/apps.css";
import "../../shared/styles/workbench.css";
import Icon from "../../shared/ui/Icon";
import CustomerAccount from "../../../../components/customers/ui/storefront/account/CustomerAccount";
import PrivacyProvider from "../../../../components/shop/ui/storefront/legal/PrivacyProvider";
import LegalDocument from "../../../../components/shop/ui/storefront/legal/LegalDocument";
import ConfirmErasure from "../../../../components/shop/ui/storefront/legal/ConfirmErasure";
import ConsumerRequestForm from "../../../../components/shop/ui/storefront/legal/ConsumerRequestForm";
import BehaviorAnalytics from "./BehaviorAnalytics";
import ShopAnalytics from "../../../../extensions/apps/google-analytics/storefront/ShopAnalytics";
import ProductPage from "../../../../components/catalog/ui/storefront/catalog/ProductPage";
import { returnToCollection } from "../../../../components/catalog/ui/storefront/catalog/product-url";
import OrderCompletion from "../../../../components/checkout/ui/storefront/checkout/OrderCompletion";
import CheckoutPanel from "../../../../components/checkout/ui/storefront/checkout/CheckoutPanel";
import PaymentSession from "../../../../components/checkout/ui/storefront/checkout/PaymentSession";
import { paymentReturnAttempt } from "../../../../components/checkout/ui/storefront/checkout/payment-return";
import "../styles/shop.css";

import { StorefrontContext } from "./StorefrontContext";
import CompanyLegalPage from "./CompanyLegalPage";
import StorefrontFooter from "./StorefrontFooter";
import "../styles/company-identity.css";
import StorefrontHeader from "./StorefrontHeader";
import StorefrontHome from "./StorefrontHome";
import PublishedSite from "../../../../extensions/apps/site-builder/storefront/PublishedSite";
import ShopSite from "../../../../extensions/apps/site-builder/storefront/ShopSite";
import ModularStorefrontPage from "./ModularStorefrontPage";
import OfferSurfacePage, { offerRoute } from "./OfferSurfacePage";
import StorefrontOffers from "./StorefrontOffers";
import SeparateOrderDialog from "./SeparateOrderDialog";
import WaitingCarts from "./WaitingCarts";
import { useLocale } from "../../shared/i18n/i18n";
import { useStorefrontController } from "./useStorefrontController";
import VisitorLanguage from "./VisitorLanguage";
import "../styles/storefront-polish.css";
import "../styles/experience-polish.css";
import ChannelPreview, { channelPreview } from "./ChannelPreview";
import { ShopBrandProvider } from "../../shared/content/shop-brand";
import { useEffect, useRef } from "react";
import { observeReveal, playPageEnter } from "../../kit/tokens";
export default function Storefront(props: { onMerchant: () => void }) {
  return (
    <VisitorLanguage>
      <Shop {...props} />
    </VisitorLanguage>
  );
}
function Shop(props: { onMerchant: () => void }) {
  const { locale } = useLocale();
  const c = useStorefrontController(props);
  const returnedAttempt = paymentReturnAttempt(location.hash);
  const {
    cart,
    shopTenant,
    salesChannel,
    products,
    bag,
    order,
    w,
    error,
    s,
    setError,
    id,
    appPath,
    busy,
    add,
    save,
    account,
    setAccount,
    setBag,
    quantity,
    selection,
    buy,
    separate,
  } = c;
  const waiting = !checkoutParent() && separate.waiting.length > 0 && (
    <WaitingCarts
      carts={separate.waiting}
      busy={busy}
      onOpen={(other) => {
        separate.open(other);
        c.setOrder(undefined);
        setError("");
        setBag(true);
      }}
    />
  );
  // Motion language: reveal marked sections on scroll, and enter each route with the shop's page transition.
  const shop = useRef<HTMLDivElement>(null);
  useEffect(() => (shop.current ? observeReveal(shop.current) : undefined), []);
  const offers = offerRoute(appPath);
  const route = `${appPath}:${id ?? ""}`;
  const shown = useRef(route);
  useEffect(() => {
    if (shown.current === route || !shop.current) return;
    shown.current = route;
    playPageEnter(shop.current);
  }, [route]);
  return (
    <CurrencyContext.Provider value={cart?.price.currency ?? "EUR"}>
      <StorefrontContext.Provider value={c}>
        <ShopBrandProvider value={c.brand}>
          <PrivacyProvider token={cart?.token}>
            <AppSurfaceProvider
              public
              request={forApps((path, body) =>
                shopApi(path, body, cart?.token),
              )}
              scopeKey={`${shopTenant}:${salesChannel}`}
            >
              <StorefrontOffers>
                <PublishedSite>
                  <div className="shop" ref={shop}>
                    <ChannelPreview />
                    <BehaviorAnalytics
                      shop={shopTenant}
                      channel={salesChannel}
                      cart={cart}
                      id={id}
                      bag={bag}
                      query={c.query}
                      route={appPath}
                    />
                    {!channelPreview() && (
                      <ShopAnalytics
                        shop={shopTenant}
                        channel={salesChannel}
                        products={products}
                        cart={cart}
                        bag={bag}
                        order={order}
                      />
                    )}
                    {new URLSearchParams(location.search).get("sandbox") ===
                      "1" && (
                      <div className="sandbox-banner">
                        {w("stage")} · {w("exclusion")}
                      </div>
                    )}
                    {!checkoutParent() && <StorefrontHeader />}
                    <AppSurfaceSlot
                      location="storefront.header"
                      context={{ salesChannel }}
                    />
                    {error && (
                      <div role="alert" className="shop-error">
                        {error}
                        <button
                          aria-label={s("close")}
                          onClick={() => setError("")}
                        >
                          <Icon name="close" />
                        </button>
                      </div>
                    )}
                    {appPath === "#order-confirmed" && order ? (
                      <OrderCompletion
                        order={order}
                        onBack={returnToCollection}
                        notice={waiting}
                      />
                    ) : returnedAttempt &&
                      localStorage.getItem(
                        `rac-payment-token:${returnedAttempt}`,
                      ) ? (
                      <main className="shop-content">
                        <PaymentSession
                          id={returnedAttempt}
                          token={localStorage.getItem(
                            `rac-payment-token:${returnedAttempt}`,
                          )!}
                        />
                      </main>
                    ) : appPath.startsWith("#app/") ? (
                      <StorefrontAppPage path={appPath} />
                    ) : appPath === "#commerce-flow" ||
                      appPath.startsWith("#commerce-flow/") ? (
                      <ModularStorefrontPage
                        initialProfile={
                          appPath.startsWith("#commerce-flow/")
                            ? appPath.slice("#commerce-flow/".length)
                            : ""
                        }
                        locale={locale}
                      />
                    ) : offers ? (
                      <OfferSurfacePage {...offers} locale={locale} />
                    ) : appPath === "#withdrawal" ||
                      appPath === "#privacy-rights" ? (
                      <ConsumerRequestForm
                        token={cart?.token}
                        withdrawal={appPath === "#withdrawal"}
                      />
                    ) : appPath.startsWith("#privacy-erase/") ? (
                      <ConfirmErasure path={appPath} />
                    ) : appPath.startsWith("#legal/") ? (
                      <LegalDocument kind={appPath.slice(7)} />
                    ) : appPath === "#legal" ? (
                      <CompanyLegalPage />
                    ) : checkoutParent() ? null : id ? (
                      <ProductPage
                        id={id}
                        cart={cart}
                        onAdd={add}
                        onConfigure={c.configure}
                      />
                    ) : (
                      <ShopSite fallback={<StorefrontHome />} />
                    )}
                    {!checkoutParent() && (
                      <StorefrontFooter
                        name={c.brand}
                        testPayment={c.cart?.availablePaymentMethods.some(
                          (method) => method.mode === "simulated",
                        )}
                      />
                    )}
                    {account && !channelPreview() && (
                      <CustomerAccount
                        initialPage={account}
                        cart={cart}
                        onCart={save}
                        onClose={() => setAccount(false)}
                      />
                    )}
                    {separate.question && (
                      <SeparateOrderDialog
                        question={separate.question}
                        onStart={separate.start}
                      />
                    )}
                    {bag && (
                      <CheckoutPanel
                        cart={cart}
                        requestError={error}
                        notice={waiting}
                        order={order}
                        busy={busy}
                        onClose={() => {
                          returnFromCheckout();
                          setBag(false);
                        }}
                        onQuantity={quantity}
                        onSelection={selection}
                        onCart={save}
                        preview={channelPreview()}
                        onBuy={buy}
                        onCoupons={async (codes) => {
                          const result = await shopApi<Cart>(
                            "/store-api/checkout/coupons",
                            { codes, revision: cart?.revision },
                            cart?.token,
                            "PUT",
                          );
                          save(result);
                        }}
                      />
                    )}
                  </div>
                </PublishedSite>
              </StorefrontOffers>
            </AppSurfaceProvider>
          </PrivacyProvider>
        </ShopBrandProvider>
      </StorefrontContext.Provider>
    </CurrencyContext.Provider>
  );
}
