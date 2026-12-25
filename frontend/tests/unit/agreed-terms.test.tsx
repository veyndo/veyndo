/** A buyer agrees to a time and to a price rule: basket and check-out, confirmation and order page say both in the words of the offer page. */
import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import CheckoutSummary from "../../../components/checkout/ui/storefront/checkout/CheckoutSummary";
import OrderCompletion from "../../../components/checkout/ui/storefront/checkout/OrderCompletion";
import AccountOrderDetail from "../../../components/customers/ui/storefront/account/AccountOrderDetail";
import type { CustomerOrder } from "../../../components/customers/ui/storefront/account/account-types";
import { windowText } from "../../src/kit/storefront";
import type { Cart, CartOffer, Order } from "../../src/shared/api/shop-api";
import { agreedTerms } from "../../src/shared/commerce/agreed-terms";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import { cart } from "./fixtures";

afterEach(cleanup);
beforeEach(() =>
  history.replaceState(null, "", "/?shop=unit-shop&language=de-DE"),
);

const part = (
  lineId: string,
  label: string,
  totalPrice: number,
  offer: Partial<CartOffer>,
) => ({
  id: "studio",
  label,
  quantity: 1,
  minPurchase: 1,
  purchaseSteps: 1,
  price: { unitPrice: totalPrice, totalPrice },
  offer: { lineId, offerId: "offer:day", offerVersion: 1, ...offer },
});
const time = { startsAt: 1_798_880_400, endsAt: 1_798_909_200, reserved: true };
const snapshot: Cart = {
  ...cart,
  price: { ...cart.price, currency: "EUR", totalPrice: 419 },
  lineItems: [
    part("day", "Studio", 390, { charge: "once", time }),
    part("power", "Strom", 0, {
      charge: "usage",
      tariff: { unit: "kWh", currency: "EUR", minorPerUnit: 42 },
    }),
    part("locker", "Schließfach", 29, { charge: "recurring", period: "month" }),
  ],
};
const order: Order = {
  id: "order",
  orderNumber: "HA-1",
  revision: 1,
  state: "open",
  cart: snapshot,
  payment: { provider: "simulated", state: "authorized" },
};

const pages = {
  "basket and check-out": () => (
    <CheckoutSummary
      cart={snapshot}
      busy={false}
      reviewed
      onCoupons={vi.fn()}
      onQuantity={vi.fn()}
      onClose={vi.fn()}
    />
  ),
  confirmation: () => <OrderCompletion order={order} onBack={vi.fn()} />,
  "order page": () => (
    <AccountOrderDetail
      id="order"
      onBack={vi.fn()}
      onOrder={vi.fn()}
      downloads={[]}
      download={vi.fn()}
      busy={false}
      run={async (fn) => fn()}
      onError={vi.fn()}
      loadOrder={async () => order as CustomerOrder}
    />
  ),
};

it.each(Object.entries(pages))("%s", async (_, page) => {
  render(page(), { wrapper: LocaleProvider });
  // The parts of an offer can be sold as the same product, and each keeps its own terms.
  const line = async (label: string) =>
    within((await screen.findByText(label)).closest("article")!);
  const day = await line("Studio");
  expect(
    day.getByText(windowText("de-DE", time.startsAt, time.endsAt)),
  ).toBeVisible();
  const power = await line("Strom");
  expect(power.getByText("0,42 € je kWh")).toBeVisible();
  expect(power.getByText("nach Verbrauch")).toBeVisible();
  expect(power.queryByText(/0,00/)).toBeNull();
  expect((await line("Schließfach")).getByText("jeden Monat")).toBeVisible();
});

it("says nothing about a line that is sold by itself or was ordered before", () => {
  expect(agreedTerms(undefined, "de-DE")).toEqual({
    notes: [],
    byUsage: false,
  });
  const before = { lineId: "day", offerId: "offer:day", offerVersion: 1 };
  expect(agreedTerms(before, "de-DE").notes).toEqual([]);
});
