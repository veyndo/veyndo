/** When goods arrive and that nothing arrives is one answer of the server; basket, check-out, confirmation, order page and Studio say it alike. */
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import CheckoutDetails from "../../../components/checkout/ui/storefront/checkout/CheckoutDetails";
import CheckoutSummary from "../../../components/checkout/ui/storefront/checkout/CheckoutSummary";
import OrderCompletion from "../../../components/checkout/ui/storefront/checkout/OrderCompletion";
import AccountOrderDetail from "../../../components/customers/ui/storefront/account/AccountOrderDetail";
import type { CustomerOrder } from "../../../components/customers/ui/storefront/account/account-types";
import OrderPaymentDelivery from "../../../components/orders/ui/admin/orders/OrderPaymentDelivery";
import { arrivalText } from "../../src/kit/storefront";
import type { Cart, Order, Shipping } from "../../src/shared/api/shop-api";
import { somethingTravels } from "../../src/shared/commerce/arrivals";
import { emptyAddress } from "../../src/shared/customer/customer-types";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import { cart } from "./fixtures";

afterEach(cleanup);
beforeEach(() =>
  history.replaceState(null, "", "/?shop=unit-shop&language=de-DE"),
);

/** Wednesday, 30 December 2026, eight in the morning in Berlin. */
const startsAt = 1_798_614_000;
const method = (id: string, name: string) =>
  ({ id, name, countries: ["DE"], price: 0, active: true }) as Shipping;
const pickup = method("pickup", "Abholung");
const parcel = method("standard", "Standardversand");
const booked = {
  earliest: "2026-12-30",
  latest: "2026-12-30",
  basis: "booked-start" as const,
  startsAt,
};
const soon = {
  earliest: "2026-12-28",
  latest: "2026-12-30",
  basis: "calendar-days" as const,
};
const address = {
  ...emptyAddress("DE"),
  name: "Fixture Buyer",
  street: "Test Street 1",
};
const line = {
  id: "studio",
  label: "Studio",
  quantity: 1,
  minPurchase: 1,
  purchaseSteps: 1,
  price: { unitPrice: 680, totalPrice: 680 },
};
/** A cart as the server states it: with the deliveries its goods travel in, or with none of them. */
const bought = (deliveries: Cart["deliveries"]): Cart => ({
  ...cart,
  requiresShipping: deliveries.length > 0,
  lineItems: [line],
  checkout: { ...cart.checkout, address, billingAddress: address },
  deliveries,
  shippingMethodOptions: deliveries.length ? [pickup, parcel] : [],
  paymentMethodOptions: [
    { id: "card", name: "Karte", mode: "simulated", active: true } as never,
  ],
});
const placed = (snapshot: Cart): Order => ({
  id: "order",
  orderNumber: "H9-1",
  revision: 1,
  state: "open",
  cart: snapshot,
  payment: { provider: "simulated", state: "authorized" },
  deliveries: snapshot.deliveries.map((delivery) => ({
    state: "open",
    shippingMethod: pickup,
    ...delivery,
  })),
});
const pages = {
  "basket and check-out": (snapshot: Cart) => (
    <CheckoutSummary
      cart={snapshot}
      busy={false}
      reviewed={false}
      onCoupons={vi.fn()}
      onQuantity={vi.fn()}
      onClose={vi.fn()}
    />
  ),
  confirmation: (snapshot: Cart) => (
    <OrderCompletion order={placed(snapshot)} onBack={vi.fn()} />
  ),
  "order page": (snapshot: Cart) => (
    <AccountOrderDetail
      id="order"
      onBack={vi.fn()}
      onOrder={vi.fn()}
      downloads={[]}
      download={vi.fn()}
      busy={false}
      run={async (fn) => fn()}
      onError={vi.fn()}
      loadOrder={async () =>
        ({
          ...placed(snapshot),
          billingAddress: address,
          shippingAddress: address,
        }) as unknown as CustomerOrder
      }
    />
  ),
};
const show = (page: React.ReactNode) =>
  render(<>{page}</>, { wrapper: LocaleProvider });

it.each(Object.entries(pages))(
  "%s: a booked day is no parcel",
  async (_, page) => {
    const { container } = show(page(bought([])));
    await screen.findByText("Studio");
    expect(container).not.toHaveTextContent(
      /Lieferung|Lieferadresse|Versand|Paket|Abholung/,
    );
  },
);

it.each(Object.entries(pages))(
  "%s: hired goods are there when their time begins",
  async (_, page) => {
    const deliveries = [
      { deliveryDate: soon, shippingMethod: parcel },
      { deliveryDate: booked, shippingMethod: pickup },
    ];
    show(page(bought(deliveries)));
    const texts = [
      arrivalText("de-DE", soon),
      arrivalText("de-DE", { ...booked, pickup: true }),
    ];
    for (const text of texts)
      expect(await screen.findByText(text)).toBeVisible();
    expect(texts[0]).toBe("Lieferung: 28. Dez. 2026 — 30. Dez. 2026");
    expect(texts[1]).toMatch(
      /^Abholung zu deinem Termin: Mi\., 30\. Dezember 2026, \d+(:\d\d)? Uhr$/,
    );
  },
);

it.each(Object.entries(pages))(
  "%s: shipping that was charged is stated, whatever travels",
  async (_, page) => {
    // An earlier release charged a method for a booked day, and an app can add to the shipping of downloads.
    const charged = {
      ...bought([]),
      requiresShipping: undefined,
      shippingCosts: { totalPrice: 4.9 },
    } as unknown as Cart;
    show(page(charged));
    await screen.findByText("Studio");
    expect(screen.getByText("4,90 €")).toBeVisible();
  },
);

it("speaks of a parcel on the way and of its address only where one is sent", async () => {
  for (const page of [pages["order page"], pages.confirmation]) {
    const tracked = page === pages["order page"];
    show(page(bought([{ deliveryDate: booked, shippingMethod: pickup }])));
    await screen.findByText("Studio");
    expect(screen.queryByText("Lieferadresse")).toBeNull();
    expect(screen.queryByText(/Sendungsverfolgung/)).toBeNull();
    cleanup();
    show(page(bought([{ deliveryDate: soon, shippingMethod: parcel }])));
    expect(await screen.findByText("Lieferadresse")).toBeVisible();
    expect(screen.queryAllByText(/Sendungsverfolgung/)).toHaveLength(
      tracked ? 1 : 0,
    );
    cleanup();
  }
});

it("asks for a method and an address of a delivery only when something travels", () => {
  const details = (deliveries: Cart["deliveries"]) => {
    const snapshot = bought(deliveries);
    // Another address was chosen, perhaps before the goods left the cart.
    snapshot.checkout.address = { ...address, street: "Elsewhere 2" };
    show(
      <CheckoutDetails
        cart={snapshot}
        selection={snapshot.checkout}
        onChange={vi.fn()}
        onCart={vi.fn()}
        onSubmit={vi.fn()}
        busy={false}
      />,
    );
  };
  details([]);
  expect(screen.queryByText("Versandart")).toBeNull();
  expect(screen.queryByRole("checkbox")).toBeNull();
  expect(screen.queryByDisplayValue("Elsewhere 2")).toBeNull();
  expect(screen.getByDisplayValue("Test Street 1")).toBeVisible();
  expect(screen.getByRole("group", { name: "Zahlungsart" })).toBeVisible();
  expect(screen.queryByText(/Lieferung/)).toBeNull();
  cleanup();
  details([{ deliveryDate: booked, shippingMethod: pickup }]);
  expect(screen.getByText("Versandart")).toBeVisible();
  expect(screen.getByRole("checkbox")).not.toBeChecked();
  expect(screen.getByDisplayValue("Elsewhere 2")).toBeVisible();
});

it("tells the merchant from when goods are needed, and that nothing is shipped", () => {
  const studio = (deliveries: Cart["deliveries"]) =>
    show(
      <OrderPaymentDelivery
        order={placed(bought(deliveries))}
        busy={false}
        rights={[]}
        onAction={vi.fn()}
        onChanged={vi.fn()}
      />,
    );
  studio([{ deliveryDate: booked, shippingMethod: pickup }]);
  expect(
    screen.getByText(/Gebraucht ab: Mi\., 30\. Dezember 2026/),
  ).toBeVisible();
  cleanup();
  studio([]);
  expect(
    screen.getByText("Zu dieser Bestellung wird nichts verschickt."),
  ).toBeVisible();
});

it("reads the answer of an earlier release as it was meant", () => {
  expect(somethingTravels({})).toBe(true);
  expect(somethingTravels({ deliveries: [] })).toBe(false);
  expect(somethingTravels({ requiresShipping: true, deliveries: [] })).toBe(
    true,
  );
  // One day is written once, and goods that wait to be collected are not delivered.
  const today = { earliest: "2026-12-25", latest: "2026-12-25" };
  expect(arrivalText("de-DE", today)).toBe("Lieferung: 25. Dez. 2026");
  expect(arrivalText("de-DE", { ...today, pickup: true })).toBe(
    "Abholbereit ab 25. Dez. 2026",
  );
});
