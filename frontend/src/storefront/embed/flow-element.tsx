/** `<veyndo-commerce-flow>`: one published offer of a shop on any website, with its live price, times and steps; the order is placed in the shop's own checkout. */
import { useMemo, useState } from "react";
import { createRoot, type Root } from "react-dom/client";
import { QueryProvider } from "../../kit/query";
import {
  cartSummary,
  checkoutEvent,
  storefrontText,
} from "../../kit/storefront";
import { Notice } from "../../kit/ui";
import { agreedTerms } from "../../shared/commerce/agreed-terms";
import { arrivals, shippingCost } from "../../shared/commerce/arrivals";
import { lineKey } from "../../shared/commerce/cart-offers";
import { OfferFlow } from "../../shared/commerce/offer-flow";
import { OfferSession } from "../../shared/commerce/offer-session";
import { contentText } from "../../shared/i18n/content-language";
import {
  embeddedShop,
  shopOrigin,
  type EmbeddedCart,
  type EmbeddedShop,
} from "./shop-client";

const element = "veyndo-commerce-flow";
/** A shop or offer ID as the shop itself admits it. */
const identifier = /^(?!\.+$)[A-Za-z0-9._:-]{1,200}$/;

function EmbeddedFlow({
  origin,
  tenant,
  channel,
  profile,
  locale,
  onCheckout,
}: EmbeddedShop & {
  profile: string;
  /** Opens the shop's checkout. */
  onCheckout: (address: string) => void;
}) {
  const t = storefrontText(locale);
  const shop = useMemo(
    () => embeddedShop({ origin, tenant, channel, locale }),
    [origin, tenant, channel, locale],
  );
  const [cart, setCart] = useState<EmbeddedCart>();
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState("");
  const Summary = cartSummary.Component;
  return (
    <OfferSession
      scope={JSON.stringify([origin, tenant, channel, locale])}
      tenant={tenant}
      locale={locale}
      request={shop.request}
      buyer="guest"
      addToCart={async (items) => setCart(await shop.add(items))}
      holds={shop.holds}
      accountHref={shop.offerPage}
    >
      {/* The parts of the offer are headings of the third level, whatever the website around them starts with. */}
      <h2 className="vy-visually-hidden">{t("offer")}</h2>
      <OfferFlow profile={profile} locale={locale} />
      {cart && (
        <Summary
          locale={locale}
          currency={cart.price.currency ?? "EUR"}
          priceKind={cart.price.taxStatus === "net" ? "net" : "gross"}
          busy={busy}
          lines={cart.lineItems.map((line) => ({
            id: lineKey(line),
            label: line.label,
            quantity: line.quantity,
            unitPrice: line.price.unitPrice,
            total: line.price.totalPrice,
            minPurchase: line.minPurchase,
            purchaseSteps: line.purchaseSteps,
            ...agreedTerms(line.offer, locale),
          }))}
          // Line totals already include them.
          discounts={(cart.discounts ?? []).map(({ id, name, amount }) => ({
            id,
            label: contentText(name, locale, locale) || id,
            amount,
          }))}
          shipping={shippingCost(cart)}
          deliveries={arrivals(cart.deliveries)}
          total={cart.price.totalPrice}
          onCheckout={() => {
            if (busy) return;
            setBusy(true);
            setFailed("");
            void shop
              .checkout(cart.revision)
              .then((address) => {
                setCart(undefined);
                onCheckout(address);
              })
              .catch((error: Error) =>
                setFailed(t("checkoutFailed", { reason: error.message })),
              )
              .finally(() => setBusy(false));
          }}
        />
      )}
      {failed && <Notice tone="danger">{failed}</Notice>}
    </OfferSession>
  );
}

/**
 * Defines `<veyndo-commerce-flow tenant="…" profile="…">`. Both attributes are required: without them the element
 * names what is missing and asks no shop. `shop` is the shop's address where the script comes from elsewhere,
 * `channel` a sales channel and `locale` the language. Before the page leaves for the checkout the element fires
 * `veyndo:checkout` with the address; a host that opens it itself calls `preventDefault()`.
 */
export function registerFlowElement(
  scriptOrigin: string,
  registry: CustomElementRegistry = customElements,
  open: (address: string) => void = (address) => location.assign(address),
) {
  if (registry.get(element)) return;
  registry.define(
    element,
    class extends HTMLElement {
      static observedAttributes = [
        "profile",
        "tenant",
        "shop",
        "channel",
        "locale",
      ];
      private root?: Root;
      connectedCallback() {
        this.render();
      }
      attributeChangedCallback() {
        if (this.isConnected) this.render();
      }
      disconnectedCallback() {
        const root = this.root;
        this.root = undefined;
        if (root) queueMicrotask(() => root.unmount());
      }
      private render() {
        const read = (name: string) => this.getAttribute(name)?.trim() ?? "";
        const locale = read("locale") || document.documentElement.lang || "en";
        const shop = {
          tenant: read("tenant"),
          profile: read("profile"),
          channel: read("channel"),
          origin: shopOrigin(read("shop") || scriptOrigin) ?? "",
        };
        const wrong = !identifier.test(shop.tenant)
          ? "tenant"
          : !identifier.test(shop.profile)
            ? "profile"
            : !shop.origin
              ? "shop"
              : shop.channel && !identifier.test(shop.channel)
                ? "channel"
                : "";
        this.toggleAttribute("data-invalid", !!wrong);
        this.root ??= createRoot(this);
        this.root.render(
          wrong ? (
            <Notice tone="danger">
              {storefrontText(locale)("flowAttribute", { name: wrong })}
            </Notice>
          ) : (
            <QueryProvider
              key={JSON.stringify([shop, locale])}
              scope={shop.tenant}
            >
              <EmbeddedFlow
                {...shop}
                locale={locale}
                onCheckout={(address) => {
                  const admitted = this.dispatchEvent(
                    new CustomEvent(checkoutEvent, {
                      detail: { address },
                      bubbles: true,
                      composed: true,
                      cancelable: true,
                    }),
                  );
                  if (admitted) open(address);
                }}
              />
            </QueryProvider>
          ),
        );
      }
    },
  );
}
