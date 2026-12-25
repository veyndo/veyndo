/** shop api: Typed commerce contracts, merchant/store transports and binary download helper. */
import type { ApiPath } from "../../kit/api";
import type { AgentStreamEvent } from "./agent-stream";
import { requestJson } from "./request-json";
import { shopScope } from "./shop-scope";
import { responseError } from "../i18n/errors-i18n";
import { getLocale } from "../i18n/i18n";
import {
  customerSessionHeaders,
  acceptCustomerSession,
  forgetCustomerSession,
  customerSessionGeneration,
} from "./customer-session";
import { browserCredential } from "./browser-session";
import type { ConfigurationSnapshot } from "./configuration-types";
import type { DeliveryDate } from "../commerce/arrivals";
import type { PriceElsewhere, UsageTariff } from "../commerce/offer-model";
export type CurrencyDefinition = {
  code: string;
  scale: number;
  rate: string;
  strategy: "automatic" | "fixed";
};
export type CurrencyConfig = {
  baseCurrency: string;
  pricingCurrency?: string;
  defaultCurrency: string;
  enabled: string[];
  definitions: CurrencyDefinition[];
  autoRefresh: boolean;
  rateSource: "manual" | "ecb";
  rateDate: string | null;
};
export type CurrencyContext = {
  code: string;
  scale: number;
  factor: string;
  baseCurrency: string;
  strategy: string;
  rateSource: string;
  rateDate: string | null;
};
/** What a product costs in the other kind of purchase, where the shopper's two addresses make that another price. */
type ElsewherePrice = {
  price: number;
  tax_rate: number;
  calculated_price: Price;
};
export type Product = PriceElsewhere<ElsewherePrice> & {
  id: string;
  product_number?: string;
  parent_id?: string;
  name: string;
  description: string;
  category: string;
  price: number;
  currency?: string;
  calculated_price?: Price;
  tax_rate: number;
  stock: number;
  revision: number;
  options: Record<string, string>;
  media: (import("../media/product-media").ProductMedia & {
    caption?: string;
  })[];
  properties: Record<string, string>;
  min_purchase: number;
  purchase_steps: number;
  max_purchase?: number;
  delivery_days: number;
  list_price?: number;
  extra?: {
    seo?: Record<string, { title: string; description: string; slug: string }>;
    specifications?: Record<string, Record<string, string>>;
    crossSelling?: string[];
    shippingFree?: boolean;
    digital?: boolean;
    compliance?: Record<string, unknown>;
    /** Effective names of this product's option values in the requested language. */
    optionLabels?: Record<string, string>;
    /** Stored names per option group, value key and content language (family root). */
    optionValues?: Record<
      string,
      Record<string, Record<string, string | null | undefined>>
    >;
    richDescription?: Record<
      string,
      import("../content/RichDescription").RichBlock[]
    >;
  };
};
export type Selection = {
  paymentFunding?: {
    save: boolean;
    id?: string | null;
    offSession?: boolean;
  } | null;
  country: string;
  shippingMethodId: string;
  paymentMethodId: string;
  address?: import("../customer/customer-types").Address | null;
  billingAddress?: import("../customer/customer-types").Address | null;
  billingAddressId?: string | null;
  shippingAddressId?: string | null;
  customerEmail?: string | null;
};
export type Shipping = {
  id: string;
  name: string;
  translations?: import("../geography/geography-types").TextMap;
  description?: string;
  price: number;
  freeAbove: number | null;
  minDays: number;
  maxDays: number;
  countries: string[];
  active: boolean;
  taxType: string;
};
export type Payment = {
  provider?: string;
  providerMethod?: string;
  captureMode?: "capture" | "authorize";
  /** Days after the order in which its price is due; without them it is due with the order. */
  netDays?: number;
  id: string;
  name: string;
  translations?: import("../geography/geography-types").TextMap;
  description?: string;
  countries?: string[];
  restrictedCountries?: boolean;
  active: boolean;
  businessOnly: boolean;
  mode: string;
};
/** A business model the shop runs, pinned to the version the merchant activated. */
export type BusinessModelRef = { id: string; version: string };
export type Config = {
  activeBusinessModels?: BusinessModelRef[];
  currencies?: CurrencyConfig;
  legal?: import("../legal/legal-types").LegalConfig;
  customerGroups?: import("../customer/customer-types").CustomerGroup[];
  countries: string[];
  mainLocale?: string;
  locales?: string[];
  countryDefinitions?: import("../geography/geography-types").Country[];
  taxes: import("../geography/geography-types").TaxClass[];
  shipping: Shipping[];
  payments: Payment[];
};
export type Price = {
  calculatedTaxes?: { tax: number; taxRate: number; price: number }[];
  unitPrice: number;
  totalPrice: number;
  listPrice?: { price: number; percentage: number };
  referencePrice?: { price: number; reference_unit: number; unit_name: string };
};
export type Order = {
  id: string;
  orderNumber: string;
  revision: number;
  state: string;
  cart: Cart;
  payment: {
    provider: string;
    attemptId?: string;
    state: string;
    realMoneyCharged?: boolean;
    method?: Payment;
  };
  deliveries?: {
    state: string;
    trackingCode?: string;
    trackingUrl?: string;
    shippingMethod: Shipping;
    deliveryDate: DeliveryDate;
  }[];
};
/** The part of a published offer a cart line stands for. */
export type CartOffer = {
  lineId: string;
  offerId: string;
  offerVersion: number;
  name?: string;
  /** The time it is booked for, in seconds; `reserved` once the shop holds a place for it. */
  time?: { startsAt: number; endsAt: number; reserved: boolean };
  charge?: "once" | "recurring" | "usage" | "milestone";
  /** How often its price is due, or the span its tariff counts for. */
  period?: string;
  tariff?: UsageTariff;
};
export type Cart = {
  checkoutService?: {
    legalPolicyVersion: string;
    paypalSandbox?: true;
    transport?: "same-origin" | "direct";
  };
  locale?: string;
  savedConfigurations?: {
    app: string;
    productId: string;
    fields: Record<string, unknown>;
  }[];
  b2b?: {
    quoteId?: string;
    unitId: string;
    purchaseOrder: string;
    costCenter: string;
    budgetAvailable: boolean;
    approvalRequired: boolean;
    approval?: { id: string; state: string };
  };
  currencyContext?: CurrencyContext;
  availableCurrencies?: string[];
  legal?: { requiresDigital: boolean; strictCheckout: boolean };
  couponCodes?: string[];
  discountTotal?: number;
  discounts?: {
    id: string;
    name: Record<string, string>;
    kind: string;
    amount: number;
  }[];
  id: string;
  token: string;
  revision: number;
  status: string;
  customerGroup: string;
  customerId?: string | null;
  customerEmail?: string | null;
  checkout: Selection;
  availableCountries: string[];
  selectionNeedsConfirmation?: boolean;
  lineItems: {
    id: string;
    label: string;
    media?: Product["media"];
    quantity: number;
    minPurchase: number;
    purchaseSteps: number;
    maxPurchase?: number;
    price: Price;
    /** The published offer the line is part of. */
    offer?: CartOffer;
    appConfigurations?: ConfigurationSnapshot[];
    configuration?: ConfigurationSnapshot;
  }[];
  shippingCosts: { totalPrice: number };
  shippingMethodOptions?: Shipping[];
  paymentMethodOptions?: Payment[];
  availableShippingMethods: Shipping[];
  availablePaymentMethods: Payment[];
  /** Whether anything of the cart travels; without it no method and no address of a delivery is asked for. */
  requiresShipping?: boolean;
  deliveries: { deliveryDate: DeliveryDate; shippingMethod?: Shipping }[];
  /** The payment term of the chosen method and the last day to pay. */
  paymentTerms?: { netDays: number; dueDate: string };
  price: {
    currency?: string;
    currencyScale?: number;
    totalMinor?: string;
    positionPrice: number;
    totalPrice: number;
    netPrice: number;
    tax: number;
    taxStatus: string;
  };
  order?: Order;
};
export type Review = {
  id: string;
  author: string;
  rating: number;
  title: string;
  content: string;
  verifiedPurchase: boolean;
  imported?: boolean;
  demo: boolean;
  approved?: boolean;
  productId?: string;
};
export type Detail = {
  product: Product;
  familyId: string;
  variants: Product[];
  variantsPagination: {
    nextCursor: string | null;
    hasMore: boolean;
    limit: number;
  };
  calculatedPrices: {
    quantity: number;
    price: Price;
    discountPercent: number;
  }[];
  taxStatus: string;
  country: string;
  delivery?: { method: Shipping; minDays: number; maxDays: number };
  reviews: { count: number; average: number; elements: Review[] };
};
export function getContentLocale() {
  return new URLSearchParams(location.search).get("language") ?? getLocale();
}
export async function shopApi<T = unknown>(
  path: ApiPath,
  body?: unknown,
  token?: string,
  method?: string,
  merchant?: string,
  stream?: { signal: AbortSignal; onEvent: AgentStreamEvent },
): Promise<T> {
  const shop = shopScope();
  const channel =
    new URLSearchParams(location.search).get("channel") ?? "default";
  const customerHeaders = customerSessionHeaders(shop);
  const sessionGeneration = customerSessionGeneration(shop);
  const init: RequestInit = {
    method: method ?? (body === undefined ? "GET" : "POST"),
    signal: stream?.signal,
    headers: {
      ...(stream ? { Accept: "text/event-stream" } : {}),
      "Content-Type": "application/json",
      "x-commerce-locale": getContentLocale(),
      ...(localStorage.getItem(`rac-currency:${shop}:${channel}`)
        ? {
            "x-commerce-currency": localStorage.getItem(
              `rac-currency:${shop}:${channel}`,
            )!,
          }
        : {}),
      "sw-sales-channel-id": channel,
      ...customerHeaders,
      "x-tenant": shop,
      ...(token ? { "sw-context-token": token } : {}),
      ...(merchant ||
      (new URLSearchParams(location.search).get("sandbox") === "1"
        ? browserCredential()
        : "")
        ? {
            Authorization: `Bearer ${merchant || browserCredential()}`,
          }
        : {}),
    },
    body: body === undefined ? undefined : JSON.stringify(body),
  };
  const r = await requestJson(path, init, stream?.onEvent);
  const v = r.value;
  const sameSession = customerSessionGeneration(shop) === sessionGeneration;
  if (
    r.ok &&
    v.customerToken &&
    sameSession &&
    [
      "/store-api/account/login",
      "/store-api/account/register",
      "/store-api/account/password",
    ].includes(path)
  )
    acceptCustomerSession(shop, v);
  if (
    shopScope() === shop &&
    r.status === 409 &&
    v.errors?.[0]?.detail?.startsWith("Currency unavailable") &&
    path === "/store-api/checkout/cart" &&
    body !== undefined &&
    method !== "PUT"
  ) {
    const key = `rac-currency:${shop}:${channel}`;
    if (localStorage.getItem(key)) {
      localStorage.removeItem(key);
      return shopApi<T>(path, body, token, method, merchant);
    }
  }

  if (
    sameSession &&
    r.status === 401 &&
    path.startsWith("/store-api/") &&
    v.errors?.[0]?.detail === "Customer session expired"
  ) {
    forgetCustomerSession(shop);
    if (
      shopScope() === shop &&
      path === "/store-api/checkout/cart" &&
      body !== undefined &&
      method !== "PUT"
    )
      return shopApi<T>(path, body, token, method, merchant);
  }
  if (!r.ok)
    throw Object.assign(
      responseError(v.errors?.[0]?.detail ?? r.statusText, r.status, {
        documents: v.errors?.[0]?.documents,
      }),
      {
        customerScope: { tenant: shop, generation: sessionGeneration },
        ...(r.checkoutAdmissionRefused
          ? { checkoutAdmissionRefused: true }
          : {}),
      },
    );
  return v;
}
