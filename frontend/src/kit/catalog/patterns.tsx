/** Composed patterns: the storefront parts as catalog entries; commerce data must come bound from host-admitted data. */
import { z } from "zod";
import {
  accountOverview,
  capacitySlot,
  cartSummary,
  checkoutSteps,
  entitlementList,
  recordList,
  offerBundle,
  orderList,
  productCard,
  productSummary,
  usageMeter,
  type AnyPart,
} from "../storefront";
import { defineEntry, type CatalogEntry, type Surface } from "./define";
import { identifier } from "./fields";

const opened = z.object({
  kind: z.enum(["line", "order", "page"]),
  id: z.string().max(200),
});

type PatternSpec = {
  examples?: CatalogEntry["examples"];
  name: string;
  part: AnyPart;
  description: string;
  hostData: string[];
  events: CatalogEntry["events"];
  surfaces: Surface[];
  a11y: CatalogEntry["a11y"];
};

/** A part's props without `locale`: the host supplies the language, not the document. */
const documentProps = (part: AnyPart) =>
  (part.schema as z.ZodObject).omit({ locale: true } as never).strict();

function pattern(spec: PatternSpec): CatalogEntry {
  const Component = spec.part.Component;
  return defineEntry({
    name: spec.name,
    kind: "pattern",
    description: spec.description,
    source: `kit/storefront#${spec.part.id}`,
    since: "1.0.0",
    props: documentProps(spec.part),
    hostData: spec.hostData,
    events: spec.events,
    a11y: spec.a11y,
    surfaces: spec.surfaces,
    render: ({ props, emit, bound, locale }) => (
      <Component
        {...props}
        locale={locale}
        onAddToCart={
          bound("addToCart")
            ? (detail: unknown) => emit("addToCart", detail)
            : undefined
        }
        onCheckout={bound("checkout") ? () => emit("checkout") : undefined}
        onOpen={
          bound("open") ? (detail: unknown) => emit("open", detail) : undefined
        }
        onQuantity={
          bound("quantity")
            ? (detail: unknown) => emit("quantity", detail)
            : undefined
        }
        onSelect={
          bound("select")
            ? (detail: unknown) => emit("select", detail)
            : undefined
        }
      />
    ),
    examples: spec.examples ?? [],
  });
}

const bag = (t: (key: string) => string) => ({
  id: "bag",
  name: t("bag"),
  url: "/products/bag",
  category: t("bagCategory"),
  price: 169,
  currency: "EUR",
  stock: 4,
});

export const patternEntries: CatalogEntry[] = [
  pattern({
    name: "ProductCard",
    part: productCard,
    description:
      "A product tile with image, name, price, tax note and stock from the shop.",
    hostData: ["product"],
    events: {},
    surfaces: ["studio", "storefront", "mcp-app"],
    examples: [
      {
        id: "card",
        state: "in stock",
        data: (t) => ({ product: bag(t) }),
        node: () => ({
          component: "ProductCard",
          props: { product: { path: "/product" } },
        }),
      },
    ],
    a11y: {
      role: "article",
      name: "content",
      notes:
        "The name links to the product page; prices come only from the host.",
    },
  }),
  pattern({
    name: "ProductSummary",
    part: productSummary,
    description:
      "The purchase area of a product: variants, price, stock and add to cart.",
    hostData: ["product", "groups", "tiers", "delivery"],
    events: {
      addToCart: {
        description: "The buyer asked to add the product.",
        payload: z.object({
          productId: identifier,
          quantity: z.number().int().min(1),
        }),
      },
      select: {
        description: "The buyer chose a variant option.",
        payload: z.object({ group: z.string(), value: z.string() }),
      },
      open: {
        description: "The buyer opened reviews or variants.",
        payload: opened,
      },
    },
    surfaces: ["storefront", "mcp-app"],
    a11y: {
      name: "content",
      notes:
        "Add to cart is a host action; the document never confirms a purchase.",
    },
  }),
  pattern({
    name: "CartSummary",
    part: cartSummary,
    description:
      "Priced cart lines, discounts, taxes and totals as the server calculated them.",
    hostData: [
      "currency",
      "lines",
      "subtotal",
      "discounts",
      "shipping",
      "tax",
      "total",
      "delivery",
      "deliveries",
    ],
    examples: [
      {
        id: "cart",
        state: "one line",
        actions: ["cart"],
        data: (t) => ({
          cart: {
            currency: "EUR",
            lines: [
              {
                id: "l1",
                label: t("bag"),
                quantity: 1,
                unitPrice: 169,
                total: 169,
                url: "/products/bag",
              },
            ],
            subtotal: 169,
            shipping: 4.9,
            total: 173.9,
          },
        }),
        node: () => ({
          component: "CartSummary",
          props: {
            currency: { path: "/cart/currency" },
            lines: { path: "/cart/lines" },
            subtotal: { path: "/cart/subtotal" },
            shipping: { path: "/cart/shipping" },
            total: { path: "/cart/total" },
          },
          action: "cart",
        }),
      },
    ],
    events: {
      quantity: {
        description: "The buyer changed a line quantity; the server reprices.",
        payload: z.object({
          lineId: z.string(),
          quantity: z.number().int().min(0),
        }),
      },
      checkout: { description: "The buyer asked to continue to checkout." },
      open: { description: "The buyer opened a line.", payload: opened },
    },
    surfaces: ["storefront", "mcp-app"],
    a11y: {
      role: "region",
      name: "content",
      notes:
        "Totals are announced as text; quantity fields are labelled per line.",
    },
  }),
  pattern({
    name: "CheckoutSteps",
    part: checkoutSteps,
    description:
      "Where the buyer is in checkout; it never implies a confirmed payment.",
    hostData: [],
    events: {},
    examples: [
      {
        id: "review",
        state: "review",
        node: () => ({
          component: "CheckoutSteps",
          props: { current: "review" },
        }),
      },
    ],
    surfaces: ["storefront", "mcp-app"],
    a11y: {
      role: "list",
      name: "content",
      notes: "The current step carries aria-current=step.",
    },
  }),
  pattern({
    name: "AccountOverview",
    part: accountOverview,
    description:
      "The account home: greeting, counts and recent orders of the signed-in customer.",
    hostData: ["name", "counts", "orders"],
    events: {
      open: {
        description: "The customer opened an order or account page.",
        payload: opened,
      },
    },
    surfaces: ["storefront"],
    a11y: {
      role: "region",
      name: "content",
      notes: "Personal data; only the storefront account host admits it.",
    },
  }),
  pattern({
    name: "OrderList",
    part: orderList,
    description: "The signed-in customer's orders.",
    hostData: ["orders"],
    events: {
      open: { description: "The customer opened an order.", payload: opened },
    },
    surfaces: ["storefront"],
    a11y: {
      role: "list",
      name: "content",
      notes: "Personal data; only the storefront account host admits it.",
    },
  }),
  pattern({
    name: "OfferBundle",
    part: offerBundle,
    description:
      "Combined offer bundle uniting physical, digital, rental, subscription or metered lines.",
    hostData: ["bundleId", "title", "lines", "totalPrice", "currency"],
    examples: [
      {
        id: "combined",
        state: "combined offer",
        actions: ["cart"],
        data: (t) => ({
          offer: {
            bundleId: "messdienst-1",
            title: t("sensorStarter"),
            currency: "EUR",
            totalPrice: 129,
            lines: [
              {
                id: "hw-1",
                label: t("sensorStarter"),
                commitment: "deliver",
                charge: "once",
                price: 99,
                currency: "EUR",
              },
              {
                id: "sw-1",
                label: t("smartPass"),
                commitment: "grant_access",
                charge: "recurring",
                price: 30,
                currency: "EUR",
              },
            ],
          },
        }),
        node: () => ({
          component: "OfferBundle",
          props: {
            bundleId: { path: "/offer/bundleId" },
            title: { path: "/offer/title" },
            currency: { path: "/offer/currency" },
            totalPrice: { path: "/offer/totalPrice" },
            lines: { path: "/offer/lines" },
          },
          action: "cart",
        }),
      },
    ],
    events: {
      addToCart: {
        description: "The buyer added the combined offer bundle.",
        payload: z.object({
          productId: identifier,
          quantity: z.number().int().min(1),
        }),
      },
      open: {
        description: "The buyer inspected a component line.",
        payload: opened,
      },
    },
    surfaces: ["storefront", "mcp-app"],
    a11y: {
      role: "region",
      name: "content",
      notes:
        "Each bundle line states its fulfilment commitment and pricing cadence.",
    },
  }),
  pattern({
    name: "CapacitySlot",
    part: capacitySlot,
    description:
      "Bookable time-window capacity slots backed by PostgreSQL FOR UPDATE pools.",
    hostData: ["resourceKey", "title", "slots"],
    examples: [
      {
        id: "slots",
        state: "available slots",
        actions: ["select"],
        data: (t) => ({
          capacity: {
            resourceKey: "studio-desk-a",
            title: t("coworkingDesk"),
            slots: [
              {
                id: "slot-0900",
                label: "09:00 - 11:00",
                remaining: 3,
                total: 5,
                selected: true,
              },
            ],
          },
        }),
        node: () => ({
          component: "CapacitySlot",
          props: {
            resourceKey: { path: "/capacity/resourceKey" },
            title: { path: "/capacity/title" },
            slots: { path: "/capacity/slots" },
          },
        }),
      },
    ],
    events: {
      select: {
        description: "The buyer chose an available time slot.",
        payload: z.object({ group: z.string(), value: z.string() }),
      },
    },
    surfaces: ["storefront", "mcp-app"],
    a11y: {
      role: "list",
      name: "content",
      notes: "Exhausted slots are explicitly disabled.",
    },
  }),
  pattern({
    name: "EntitlementList",
    part: entitlementList,
    description:
      "Customer access passes, quota counters and current entitlement lifecycle states.",
    hostData: ["holderLabel", "entitlements"],
    examples: [
      {
        id: "active-pass",
        state: "active entitlement",
        data: (t) => ({
          access: {
            holderLabel: "ACME GmbH",
            entitlements: [
              {
                id: "ent-1",
                subjectLabel: t("smartPass"),
                state: "active",
                usedCount: 2,
                maxUses: 10,
              },
            ],
          },
        }),
        node: () => ({
          component: "EntitlementList",
          props: {
            holderLabel: { path: "/access/holderLabel" },
            entitlements: { path: "/access/entitlements" },
          },
        }),
      },
    ],
    events: {
      open: {
        description: "The holder activated or redeemed an entitlement.",
        payload: opened,
      },
    },
    surfaces: ["storefront", "mcp-app"],
    a11y: {
      role: "region",
      name: "content",
      notes: "Inactive or suspended passes disable redemption controls.",
    },
  }),
  pattern({
    name: "RecordList",
    part: recordList,
    description:
      "What a customer, company or partner keeps after the purchase: rentals with returns and deposits, booked times, contracts and payouts.",
    hostData: ["records", "more"],
    examples: [
      {
        id: "rental-late",
        state: "a rental that is overdue with its deposit",
        data: (t) => ({
          rentals: {
            records: [
              {
                id: "rental-1",
                title: t("coworkingDesk"),
                state: "handed_over",
                late: true,
                endsAt: 1_785_600_000,
                orderNumber: "10042",
                orderId: "order-42",
                amounts: [{ kind: "deposit", amount: 50, currency: "EUR" }],
              },
            ],
            more: false,
          },
        }),
        node: () => ({
          component: "RecordList",
          props: {
            kind: "rentals",
            records: { path: "/rentals/records" },
            more: { path: "/rentals/more" },
          },
        }),
      },
      {
        id: "payout-open",
        state: "a partner share that is still to be paid out",
        data: () => ({
          payouts: {
            records: [
              {
                id: "share-1",
                title: "ACME GmbH",
                state: "open",
                role: "executor",
                since: 1_785_600_000,
                orderNumber: "10042",
                amounts: [{ kind: "share", amount: 72.5, currency: "EUR" }],
              },
            ],
            more: true,
          },
        }),
        node: () => ({
          component: "RecordList",
          props: {
            kind: "payouts",
            records: { path: "/payouts/records" },
            more: { path: "/payouts/more" },
          },
        }),
      },
    ],
    events: {
      open: {
        description: "The reader opened the order of a record.",
        payload: opened,
      },
    },
    surfaces: ["storefront", "mcp-app"],
    a11y: {
      role: "region",
      name: "content",
      notes:
        "Each kind is its own named region; a long list grows with a button that states how many records there are.",
    },
  }),
  pattern({
    name: "UsageMeter",
    part: usageMeter,
    description:
      "Verified metered consumption readout with free quota allowance and rated charge.",
    hostData: [
      "title",
      "periodKey",
      "unit",
      "consumed",
      "included",
      "ratedCharge",
      "currency",
    ],
    examples: [
      {
        id: "metered-month",
        state: "rated period",
        data: (t) => ({
          meter: {
            title: t("energyMeter"),
            periodKey: "2026-12",
            unit: "kWh",
            consumed: 140,
            included: 100,
            ratedCharge: 24.5,
            currency: "EUR",
          },
        }),
        node: () => ({
          component: "UsageMeter",
          props: {
            title: { path: "/meter/title" },
            periodKey: { path: "/meter/periodKey" },
            unit: { path: "/meter/unit" },
            consumed: { path: "/meter/consumed" },
            included: { path: "/meter/included" },
            ratedCharge: { path: "/meter/ratedCharge" },
            currency: { path: "/meter/currency" },
          },
        }),
      },
    ],
    events: {},
    surfaces: ["storefront", "mcp-app"],
    a11y: {
      role: "region",
      name: "content",
      notes: "Meter totals are read-only server projections.",
    },
  }),
];
