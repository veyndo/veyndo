/** A product the shop sells in an offer only: its card and its page lead to the offer, and the merchant reads and changes that in the product editor. */
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import ProductOffers from "../../../components/catalog/ui/admin/catalog/ProductOffers";
import ProductPurchase, {
  type ProductPurchaseProps,
} from "../../../components/catalog/ui/storefront/catalog/ProductPurchase";
import { resetFallbackQueryCache } from "../../src/kit/query/hooks";
import { OfferSession } from "../../src/shared/commerce/offer-session";
import ProductTile from "../../src/storefront/shell/ProductTile";

vi.mock("../../src/shared/apps/AppSlot", () => ({ default: () => null }));
vi.mock("../../src/shared/apps/AppSurfaces", () => ({
  AppSurfaceSlot: () => null,
}));

const camera = {
  id: "p-camera",
  name: "Camera",
  price: 39,
  category: "",
  description: "",
  options: {},
  stock: 5,
  min_purchase: 1,
  purchase_steps: 1,
  media: [],
};
beforeEach(resetFallbackQueryCache);
afterEach(cleanup);

/** The shop answers what `inOffers` says; a server of the release before leaves it out. */
function shop(
  children: React.ReactNode,
  inOffers?: object[],
  models: object[] = [],
) {
  const request = vi.fn(async () => ({ models, inOffers }));
  render(
    <OfferSession scope="demo" tenant="demo" request={request} buyer="guest">
      {children}
    </OfferSession>,
  );
  return request;
}
const purchase = (product = camera) => (
  <ProductPurchase
    {...({
      s: (key: string) => key,
      p: product,
      data: {
        reviews: { average: 0, count: 0 },
        variants: [],
        variantsPagination: {},
        calculatedPrices: [],
        taxStatus: "gross",
      },
      tier: { quantity: 1, price: { unitPrice: 39 }, discountPercent: 0 },
      groups: [],
      detailRequest: { current: 1 },
      id: camera.id,
      quantity: 1,
      effective: 1,
      setQuantity: vi.fn(),
      onAdd: vi.fn(),
    } as unknown as ProductPurchaseProps)}
  />
);

it("leads from the card and the page of a product to the offer that lends it", async () => {
  shop(
    <>
      <ProductTile product={camera} locale="de-DE" />
      {purchase()}
    </>,
    [{ id: camera.id, model: "camera hire", timed: true }],
  );
  const links = await screen.findAllByRole("link", { name: /Zeit wählen/ });
  expect(links).toHaveLength(2);
  for (const link of links)
    expect(link.getAttribute("href")).toMatch(
      /^\/.*#commerce-flow\/camera%20hire$/,
    );
  expect(
    screen.queryByRole("button", { name: "In den Warenkorb" }),
  ).not.toBeInTheDocument();
  expect(screen.queryByRole("spinbutton")).not.toBeInTheDocument();
  expect(
    screen.getByText("Dafür wählst du im Angebot eine Zeit."),
  ).toBeInTheDocument();
});

it.each([
  ["reserve_window", "29,00"],
  ["loan_and_return", "39,00"],
])(
  "names the price the cart charges in an offer with %s",
  async (commitment, price) => {
    const priced = {
      ...camera,
      withoutDelivery: {
        price: 29,
        tax_rate: 19,
        calculated_price: { unitPrice: 29, totalPrice: 29 },
      },
    };
    shop(
      <>
        <ProductTile product={priced} locale="de-DE" currency="EUR" />
        {purchase(priced)}
      </>,
      [{ id: camera.id, model: "hire", timed: true }],
      [
        {
          id: "hire",
          title: "Hire",
          offerPlan: {
            authority: "declared_model",
            lines: [{ lineId: "camera", commitment }],
          },
        },
      ],
    );
    await screen.findAllByRole("link", { name: /Zeit wählen/ });
    expect(screen.getAllByText(new RegExp(price))).toHaveLength(2);
  },
);

it("says that nobody can buy the product while its offer is not for sale", async () => {
  shop(purchase(), [{ id: camera.id, model: null, timed: true }]);
  expect(
    await screen.findByText("Dieses Angebot ist zurzeit nicht verfügbar."),
  ).toBeInTheDocument();
  expect(
    screen.queryByRole("button", { name: "In den Warenkorb" }),
  ).not.toBeInTheDocument();
});

it.each([
  ["another product", [{ id: "p-other", model: "hire", timed: true }]],
  ["no product, as the release before", undefined],
])(
  "sells the product as before when the shop names %s",
  async (_, inOffers) => {
    const request = shop(purchase(), inOffers);
    await waitFor(() => expect(request).toHaveBeenCalled());
    expect(
      screen.getByRole("button", { name: "In den Warenkorb" }),
    ).toBeInTheDocument();
  },
);

it("names the offers of a product and lets the merchant sell it on its own as well", async () => {
  const request = vi.fn(async () => ({
    offers: [{ id: "offer:hire", name: "Kameraverleih" }],
    products: [
      {
        id: camera.id,
        offers: ["offer:hire"],
        timed: true,
        soldAlone: false,
      },
    ],
  }));
  const onChange = vi.fn();
  const draft = { id: camera.id, revision: 1, extra: { brand: "Kept" } };
  render(
    <ProductOffers
      request={request as never}
      draft={draft as never}
      onChange={onChange}
    />,
  );
  const box = await screen.findByRole("checkbox");
  expect(box).not.toBeChecked();
  expect(screen.getByText(/Kameraverleih/)).toBeInTheDocument();
  fireEvent.click(box);
  expect(onChange).toHaveBeenCalledWith({
    ...draft,
    extra: { brand: "Kept", soldAlone: true },
  });
});
