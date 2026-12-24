/** A payment term is a setting of a method the shop confirms itself and of a company, and the buyer reads it before the order. */
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { expect, it, vi } from "vitest";
import B2BWorkspace from "../../../components/b2b/ui/admin/b2b/B2BWorkspace";
import CheckoutMethods from "../../../components/checkout/ui/storefront/checkout/CheckoutMethods";
import CheckoutSummary from "../../../components/checkout/ui/storefront/checkout/CheckoutSummary";
import MethodSettings from "../../../components/shop/ui/admin/settings/MethodSettings";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import { cart } from "./fixtures";

vi.mock("../../src/shared/apps/AppSurfaces", () => ({
  AppSurfaceSlot: () => null,
}));
vi.mock("../../src/shared/history/EntityHistory", () => ({
  default: () => null,
}));

const bank = {
  id: "bank-transfer",
  name: "bank",
  active: true,
  businessOnly: false,
  mode: "manual",
};

it("sets a term for a method the shop confirms itself and drops it with that mode", async () => {
  const user = userEvent.setup();
  const saved = vi.fn();
  function Settings() {
    const [config, setConfig] = useState<any>({
      mainLocale: "en-GB",
      locales: ["en-GB"],
      countries: ["DE"],
      shipping: [],
      payments: [bank],
    });
    saved(config.payments[0]);
    return (
      <MethodSettings
        area="payment"
        config={config}
        countries={[]}
        request={vi.fn() as any}
        patch={(part: object) => setConfig({ ...config, ...part })}
      />
    );
  }
  render(<Settings />, { wrapper: LocaleProvider });
  await user.type(screen.getByLabelText("Payment term in days"), "30");
  expect(saved).toHaveBeenLastCalledWith(
    expect.objectContaining({ netDays: 30 }),
  );
  await user.selectOptions(screen.getByLabelText("Payment mode"), "simulated");
  expect(
    screen.queryByLabelText("Payment term in days"),
  ).not.toBeInTheDocument();
  expect(saved.mock.lastCall![0].netDays).toBeUndefined();
});

it("keeps the term agreed with a company, where 0 differs from none", async () => {
  const user = userEvent.setup();
  const company = {
    id: "acme",
    revision: 1,
    data: { name: { "en-GB": "Acme" }, active: true, vatId: "" },
    units: [],
    members: [],
  };
  const request = vi.fn(async (path: string, _body?: any) => {
    if (path.endsWith("/companies")) return { companies: [company] };
    if (path.endsWith("/configuration"))
      return {
        mainLocale: "en-GB",
        locales: ["en-GB"],
        currencies: { defaultCurrency: "EUR", enabled: ["EUR"] },
        shipping: [],
        payments: [],
      };
    if (path.endsWith("/company")) return company;
    return { elements: [], id: "acme", revision: 2 };
  });
  render(<B2BWorkspace request={request as any} />, {
    wrapper: LocaleProvider,
  });
  await user.click(await screen.findByRole("button", { name: /Acme/ }));
  const term = await screen.findByLabelText("Payment term in days");
  expect(term).toHaveValue(null);
  await user.type(term, "0");
  await user.click(screen.getAllByRole("button", { name: "Save changes" })[0]);
  expect(request).toHaveBeenCalledWith(
    "/api/b2b/company.save",
    expect.objectContaining({
      data: expect.objectContaining({ paymentNetDays: 0 }),
    }),
  );
});

it("tells the buyer the days at the method and the last day beside the total", () => {
  render(
    <>
      <CheckoutMethods
        cart={
          {
            ...cart,
            availablePaymentMethods: [
              { ...bank, netDays: 30 },
              { ...bank, id: "card", name: "card" },
            ],
          } as unknown as typeof cart
        }
        selection={{ ...cart.checkout } as never}
        onChange={vi.fn()}
        disabled={false}
      />
      <CheckoutSummary
        cart={
          {
            ...cart,
            paymentTerms: { netDays: 30, dueDate: "2027-01-22" },
          } as unknown as typeof cart
        }
        busy={false}
        reviewed
        onCoupons={vi.fn()}
        onQuantity={vi.fn()}
        onClose={vi.fn()}
      />
    </>,
  );
  // The unit environment runs the German interface.
  expect(screen.getAllByText("Zahlbar innerhalb von 30 Tagen")).toHaveLength(1);
  expect(screen.getByText("Zahlbar bis 22. Jan. 2027")).toBeVisible();
});
