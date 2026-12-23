/** Cart lifecycle, authoritative checkout commands and storefront coordination. */
import { useShopperAdvice } from "./useShopperAdvice";
import { useStorefrontActions } from "./useStorefrontActions";
import { routeProductId } from "../../../../components/catalog/ui/storefront/catalog/product-url";
import { shopScope } from "../../shared/api/shop-scope";
import { cartKeyOf } from "../../shared/commerce/browser-carts";
import { useCompanyIdentity } from "./useCompanyIdentity";
import { shopBrandName } from "../../shared/content/shop-brand";
import { mediaImage } from "../../shared/media/product-media";
import {
  useStorefrontAnchors,
  useStorefrontNavigation,
} from "./useStorefrontAnchors";
import { useCatalog } from "./useCatalog";
import { channelPreview } from "./ChannelPreview";
import { useConsentedExperience } from "./useConsentedExperience";
import { usePersonalization } from "./usePersonalization";

import { useEffect, useRef, useState } from "react";
import {
  shopApi,
  type Cart,
  type Order,
  type Selection,
} from "../../shared/api/shop-api";
import { addToCart, newStorefrontCart } from "./cart-commands";
import { useSeparateOrder } from "./useSeparateOrder";
import { placeCheckoutOrder } from "../../../../components/checkout/ui/storefront/checkout/checkout-order";
import { checkoutParent } from "../../../../components/checkout/ui/storefront/checkout/embedded-checkout";
import type { AccountPage } from "../../../../components/customers/ui/storefront/account/account-types";
import { useShopText } from "../../shared/i18n/shop-i18n";
import { useCheckoutText } from "../../shared/i18n/checkout-i18n";
import { useWorkbenchText } from "../../shared/i18n/workbench-i18n";
import "../../shared/styles/apps.css";
import "../../shared/styles/workbench.css";
import { commerceEvent } from "../../../../extensions/apps/google-analytics/storefront/ShopAnalytics";
import "../styles/shop.css";
import "../styles/checkout.css";
import "../styles/order-completion.css";

const session = localStorage.getItem("rac-session") || crypto.randomUUID();
localStorage.setItem("rac-session", session);
function productId() {
  return routeProductId(new URL(location.href));
}

export function useStorefrontController({
  onMerchant,
}: {
  onMerchant: () => void;
}) {
  const { s, t, locale, setLocale } = useShopText();
  const { x } = useCheckoutText();
  const { w } = useWorkbenchText();
  const shopTenant = shopScope();
  const salesChannel =
    new URLSearchParams(location.search).get("channel") ?? "default";
  const company = useCompanyIdentity(shopTenant, salesChannel, locale);
  const cartKey = cartKeyOf(shopTenant, salesChannel);
  const transfer = useRef<{ ticket: string; promise: Promise<Cart> } | null>(
    null,
  );
  const [cart, setCart] = useState<Cart>();
  // The answer of the newest cart request, before the page has drawn it.
  const latest = useRef<Cart | undefined>(undefined);
  // The cart that is being opened; it starts anew when the language changes.
  const opening = useRef<Promise<Cart | undefined>>(Promise.resolve(undefined));
  const opened = async () => {
    for (;;) {
      const current = opening.current;
      const found = await current;
      if (current === opening.current) return found;
    }
  };
  const money = (n: number) =>
    new Intl.NumberFormat(locale, {
      style: "currency",
      currency: cart?.price.currency ?? "EUR",
    }).format(n);
  const [id, setId] = useState(productId);
  const [appPath, setAppPath] = useState(location.hash);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [bag, setBag] = useState(false);
  // A personal agent's authorization redirect opens the account at its consent request.
  const [account, setAccount] = useState<AccountPage | false>(() =>
    new URLSearchParams(location.search).has("agent_link") ? "agents" : false,
  );
  const [order, setOrder] = useState<Order>();
  const [wish, setWish] = useState("");
  const [advice, setAdvice, adviceContext, shortlist] = useShopperAdvice(
    shopTenant,
    salesChannel,
    locale,
    cart,
  );
  const [experience, setExperience] = useState<{
    variant: string;
    headline?: string;
    /** A page experiment: the assigned page (`variant` `page:<slug>`) stands in for `control`. */
    pages?: { control: string; treatment: string } | null;
  }>();
  const {
    products,
    setProducts,
    query,
    setQuery,
    category,
    setCategory,
    nextCursor,
    setNextCursor,
    pageCursor,
    setPageCursor,
    catalogLoading,
    setCatalogLoading,
    catalogRequest,
    catalog,
  } = useCatalog(cart, locale, setError);
  const {
    ranked,
    setRanked,
    personalized,
    setPersonalized,
    adaptation,
    viewed,
    setViewed,
    affinity,
    adapted,
    rank,
    list,
  } = usePersonalization(products, cart, id, shopTenant);
  const save = (c: Cart) => {
    latest.current = c;
    setCart(c);
    localStorage.setItem(cartKey, c.token);
    if (c.price.currency)
      localStorage.setItem(
        `rac-currency:${shopTenant}:${salesChannel}`,
        c.price.currency,
      );
  };
  const actions = useStorefrontActions(
    cart,
    save,
    () => setBag(true),
    cartKey,
    session,
    locale,
    opened,
  );
  const separate = useSeparateOrder({ cart, save, cartKey, session, locale });
  useStorefrontNavigation(productId, setId, setAppPath);
  useStorefrontAnchors(id, appPath);
  // `#collection/<category>` addresses one category of the native listing (shop page buttons and links use it).
  useEffect(() => {
    if (!appPath.startsWith("#collection/")) return;
    try {
      setCategory(decodeURIComponent(appPath.slice(12)) || "all");
    } catch {
      setCategory("all");
    }
  }, [appPath]);
  useEffect(() => {
    let active = true;
    const open = async (): Promise<Cart | undefined> => {
      try {
        const token = localStorage.getItem(cartKey);
        let c: Cart;
        const ticket = location.hash.startsWith("#checkout/")
          ? location.hash.slice(10)
          : undefined;
        const receiptHash =
          location.hash === "#order-confirmed"
            ? history.state?.checkoutReceipt
            : location.hash;
        const receipt =
          checkoutParent() && typeof receiptHash === "string"
            ? /^#checkout-receipt\/([a-f0-9]{32})\/([a-f0-9]{32})$/.exec(
                receiptHash,
              )
            : null;
        if (receipt) {
          c = await shopApi<Cart>(
            "/store-api/checkout/cart",
            undefined,
            receipt[2],
          );
          if (c.id !== receipt[1] || c.status !== "completed" || !c.order)
            throw new Error(x("receiptUnavailable"));
          if (!active) return;
          history.replaceState(
            { checkoutReceipt: receipt[0] },
            "",
            `/checkout${location.search}#order-confirmed`,
          );
          setAppPath("#order-confirmed");
          setOrder(c.order);
        } else if (ticket) {
          if (transfer.current?.ticket !== ticket)
            transfer.current = {
              ticket,
              promise: shopApi<Cart>("/store-api/checkout/handoff/consume", {
                ticket,
              }),
            };
          c = await transfer.current.promise;
          localStorage.setItem(cartKey, c.token);
          history.replaceState(null, "", `/checkout${location.search}#`);
          setBag(true);
        } else
          try {
            c = await shopApi<Cart>(
              "/store-api/checkout/cart",
              token ? undefined : { session },
              token ?? undefined,
            );
            if (
              c.status === "completed" &&
              c.order &&
              location.hash === "#order-confirmed"
            )
              setOrder(c.order);
            if (
              c.status !== "open" &&
              !location.hash.startsWith("#payment/") &&
              location.hash !== "#order-confirmed"
            )
              c = await separate.next(c.token);
          } catch {
            c = await newStorefrontCart(session);
          }
        if (!active) return;
        // A command that ran while this request was on its way left a newer revision of the same cart.
        const known = latest.current;
        if (known?.id === c.id && known.revision > c.revision) return known;
        if (receipt) setCart(c);
        else save(c);
        return c;
      } catch (e) {
        if (active) setError((e as Error).message);
      }
    };
    const experiment = async (c: Cart) => {
      try {
        const exp = await shopApi<{
          variant: string;
          headline?: string;
          pages?: { control: string; treatment: string } | null;
        }>("/api/experience", { session }, c.token);
        if (active) setExperience(exp);
      } catch (e) {
        if (active) setError((e as Error).message);
      }
    };
    opening.current = open();
    void opening.current.then((c) => {
      if (c && active && !channelPreview()) void experiment(c);
    });
    return () => {
      active = false;
    };
  }, [locale]);
  useConsentedExperience(cart, adaptation, session, setExperience);
  // Commands may overlap; the page is busy until the last one is done.
  const running = useRef(0);
  const run = async (fn: () => Promise<void>) => {
    running.current += 1;
    setBusy(true);
    setError("");
    try {
      await fn();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      running.current -= 1;
      if (!running.current) setBusy(false);
    }
  };
  const openBag = () =>
    run(async () => {
      if (cart?.status === "completed") {
        save(await separate.next(cart.token));
        setOrder(undefined);
      }
      setBag(true);
    });
  const add = (pid: string, q: number) =>
    run(async () => {
      await separate.add(
        () => actions.addProduct(pid, q),
        (other) => addToCart(other, [{ referencedId: pid, quantity: q }]),
      );
      const item = products.find((p) => p.id === pid);
      // Name, price and currency come from the cart the product now is in.
      const priced = latest.current;
      const actual = priced?.lineItems.find((i) => i.id === pid);
      commerceEvent("add_to_cart", {
        currency: priced?.price.currency ?? "EUR",
        items: [
          {
            item_id: pid,
            item_name: item?.name ?? actual?.label ?? pid,
            price:
              actual?.price.unitPrice ??
              item?.calculated_price?.unitPrice ??
              item?.price ??
              0,
            quantity: q,
          },
        ],
      });
      setBag(true);
      setOrder(undefined);
    });
  const configure = (
    app: string,
    productId: string,
    fields: Record<string, unknown>,
  ) =>
    separate.add(
      () => actions.configureProduct(app, productId, fields),
      (other) =>
        shopApi<Cart>(
          `/store-api/apps/${encodeURIComponent(app)}/configure`,
          { productId, fields, revision: other.revision },
          other.token,
        ),
    );
  /** `line` is the key of a cart line, see `lineKey`. */
  const quantity = (line: string, q: number) =>
    run(async () => {
      if (cart) await actions.setQuantity(line, q);
    });
  const selection = async (checkout: Selection) => {
    if (!cart) throw new Error(s("empty"));
    const next = await shopApi<Cart>(
      "/store-api/checkout/context",
      { revision: cart.revision, checkout },
      cart.token,
      "PUT",
    );
    save(next);
    return next;
  };
  const buy = async () => {
    if (!cart || busy) return;
    setBusy(true);
    setError("");
    try {
      const o = await placeCheckoutOrder(
        cart,
        locale,
        shopTenant,
        salesChannel,
      );
      setOrder(o);
      if (o.payment.attemptId)
        localStorage.setItem(
          `rac-payment-token:${o.payment.attemptId}`,
          cart.token,
        );
      // Keep the scoped completed-cart token for reload recovery; the next add creates a new cart.
      save({ ...o.cart, token: cart.token, status: "completed", order: o });
      setBag(false);
      location.hash = "order-confirmed";
    } catch (e) {
      // Refresh a stale quote before a second explicit purchase. Never retry a charge silently.
      try {
        save(
          await shopApi<Cart>(
            "/store-api/checkout/cart",
            undefined,
            cart.token,
          ),
        );
      } catch {
        /* preserve the current cart for recovery */
      }
      throw e;
    } finally {
      setBusy(false);
    }
  };

  const brand = shopBrandName(
    company,
    shopTenant,
    shopTenant === "nord-atelier" &&
      products.some((p) =>
        mediaImage(p.media)?.startsWith("/media/demo/fashion/"),
      )
      ? s("fashionBrand")
      : undefined,
  );
  return {
    company,
    brand,
    actions,
    separate,
    configure,
    openBag,
    onMerchant,
    s,
    t,
    money,
    locale,
    setLocale,
    w,
    shopTenant,
    salesChannel,
    cartKey,
    transfer,
    products,
    setProducts,
    cart,
    setCart,
    id,
    setId,
    appPath,
    setAppPath,
    busy,
    setBusy,
    error,
    setError,
    bag,
    setBag,
    account,
    setAccount,
    order,
    setOrder,
    query,
    setQuery,
    category,
    setCategory,
    nextCursor,
    setNextCursor,
    pageCursor,
    setPageCursor,
    catalogLoading,
    setCatalogLoading,
    catalogRequest,
    wish,
    setWish,
    advice,
    setAdvice,
    adviceContext,
    shortlist,
    ranked,
    setRanked,
    personalized,
    setPersonalized,
    adaptation,
    viewed,
    setViewed,
    experience,
    setExperience,
    save,
    catalog,
    run,
    add,
    quantity,
    selection,
    buy,
    affinity,
    adapted,
    rank,
    list,
  };
}
export type StorefrontController = ReturnType<typeof useStorefrontController>;
