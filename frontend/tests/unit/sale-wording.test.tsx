/** A sale is worded for people: items in the plural of the language, and a payment by the name of its method. */
import { render, renderHook, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { useItemCount } from "../../../components/pos/ui/admin/pos/pos-i18n";
import RegisterCheckout from "../../../components/pos/ui/admin/pos/RegisterCheckout";
import OrderPaymentDelivery from "../../../components/orders/ui/admin/orders/OrderPaymentDelivery";
import { LocaleScope } from "../../src/shared/i18n/i18n";
import type { useRegister } from "../../../components/pos/ui/admin/pos/useRegister";

const count = (locale: "en-GB" | "de-DE" | "es-ES" | "fr-FR") =>
  renderHook(() => useItemCount(), {
    wrapper: ({ children }) => (
      <LocaleScope locale={locale}>{children}</LocaleScope>
    ),
  }).result.current;

it("counts the items of a sale in the plural of the language", () => {
  expect([0, 1, 2].map(count("en-GB"))).toEqual([
    "0 items",
    "1 item",
    "2 items",
  ]);
  expect([1, 3].map(count("de-DE"))).toEqual(["1 Artikel", "3 Artikel"]);
  expect([1, 3].map(count("es-ES"))).toEqual(["1 artículo", "3 artículos"]);
  expect([0, 1, 3].map(count("fr-FR"))).toEqual([
    "0 article",
    "1 article",
    "3 articles",
  ]);
});

it("keeps the choice of the payment method beside the total and the completion", async () => {
  const select = vi.fn();
  const register = {
    cart: {
      id: "cart",
      lineItems: [{ label: "Tote", quantity: 1 }],
      checkout: { paymentMethodId: "pos-cash", country: "DE" },
      price: {
        currency: "EUR",
        currencyScale: 2,
        totalPrice: 169,
        totalMinor: "16900",
      },
    },
    options: {
      payments: [
        { id: "pos-cash", name: "Cash", mode: "cash" },
        { id: "terminal", name: "Card terminal", mode: "app" },
      ],
    },
    busy: false,
    select,
  } as unknown as ReturnType<typeof useRegister>;
  const { container } = render(
    <LocaleScope locale="en-GB">
      <RegisterCheckout register={register} />
    </LocaleScope>,
  );
  const settlement = within(container.querySelector(".pos-settlement")!);
  expect(
    settlement.getByRole("button", { name: "Complete sale" }),
  ).toBeTruthy();
  await userEvent
    .setup()
    .selectOptions(
      settlement.getByRole("combobox", { name: "Payment method" }),
      "terminal",
    );
  expect(select).toHaveBeenCalledWith({
    paymentMethodId: "terminal",
    country: "DE",
  });
});

it("names the payment of an order by its method in the language of the interface", () => {
  const order = (payment: object) => ({
    id: "order",
    payment: { state: "paid", ...payment },
    cart: { price: { currency: "EUR", currencyScale: 2 } },
    deliveries: [],
    lineItems: [],
    workflow: { actions: [] },
  });
  const card = (payment: object, locale: "en-GB" | "de-DE") => (
    <LocaleScope locale={locale}>
      <OrderPaymentDelivery
        order={order(payment)}
        busy={false}
        rights={[]}
        onAction={() => {}}
        onChanged={async () => {}}
      />
    </LocaleScope>
  );
  const cash = {
    provider: "cash",
    method: {
      id: "pos-cash",
      name: "Cash",
      translations: { en: { name: "Cash" }, de: { name: "Barzahlung" } },
    },
  };
  const view = render(card(cash, "de-DE"));
  expect(screen.getByText("Barzahlung")).toBeTruthy();
  view.rerender(card(cash, "en-GB"));
  expect(screen.getByText("Cash")).toBeTruthy();
  view.rerender(card({ provider: "manual" }, "en-GB"));
  expect(screen.getByText("Manual payment")).toBeTruthy();
});
