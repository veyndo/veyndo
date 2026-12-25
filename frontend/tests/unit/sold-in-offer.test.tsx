/** A product the shop sells in an offer only: its card and its page lead to the offer, and the merchant reads and changes that in the product editor. */
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import ProductOffers from "../../../components/catalog/ui/admin/catalog/ProductOffers";
import ProductPurchase, {
  type ProductPurchaseProps,
} from "../../../components/catalog/ui/storefront/catalog/ProductPurchase";
import { newBlock, newPage } from "../../../extensions/apps/site-builder/model";
import SiteRenderer from "../../../extensions/apps/site-builder/Renderer";
import {
  newPartRef,
  sitePart,
  SitePart,
} from "../../../extensions/apps/site-builder/site-parts";
import MemoryRecommendations from "../../../components/catalog/ui/storefront/catalog/MemoryRecommendations";
import { resetFallbackQueryCache } from "../../src/kit/query/hooks";
import type { Product } from "../../src/shared/api/shop-api";
import { OfferSession } from "../../src/shared/commerce/offer-session";
import ConciergeSelection from "../../src/storefront/shell/ConciergeSelection";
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

/** An offer of a room and what comes with it; every line names the product that prices it. */
const line = (part: string, commitment: string, product = "") => ({
  lineId: `${part}:line`,
  commitment,
  charge: "once",
  resourceType:
    commitment === "deliver" ? "catalog_product" : "capacity_window",
  resourceKey: product || `p-${part}`,
});
const offered = (lines: object[], plan: object = {}, more: object = {}) => ({
  id: "hire",
  title: "Hire",
  parameters: {
    composedOf: {},
    priceProducts: Object.fromEntries(
      lines.map((one) => {
        const { lineId, resourceKey } = one as ReturnType<typeof line>;
        return [lineId, resourceKey];
      }),
    ),
  },
  offerPlan: { authority: "declared_model", lines, ...plan },
  ...more,
});
const room = line("room", "reserve_window", camera.id);
const kit = line("kit", "deliver");
const seat = line("seat", "reserve_window");
const either = { choices: [["kit", "seat"]] };

/** A shopper with goods to Austria and invoices to Germany: 39 where goods go along, 29 where nothing travels. */
const abroad = {
  ...camera,
  product_number: "CAM-1",
  calculated_price: { unitPrice: 39, totalPrice: 39 },
  withoutDelivery: {
    price: 29,
    tax_rate: 19,
    calculated_price: { unitPrice: 29, totalPrice: 29 },
  },
} as unknown as Product;
const placed = (id: string) => (
  <SitePart
    block={{
      ...newBlock("part", "en-GB", "Part"),
      part: {
        ...newPartRef(sitePart(id)!),
        config: { productId: abroad.id },
      },
    }}
    products={[abroad]}
    language="de-DE"
  />
);
const page = newPage("default", "en-GB", "Home");
page.content.blocks = [
  { ...newBlock("products", "en-GB", "Products"), products: [abroad.id] },
];
/** Every place of the shop that names the price of a product before it is in the cart. */
const places = {
  card: <ProductTile product={abroad} locale="de-DE" currency="EUR" />,
  "product page": purchase(abroad as never),
  "comparison and the cards below it": (
    <ConciergeSelection
      ids={[abroad.id, "p-other"]}
      products={[abroad, { ...abroad, id: "p-other", price: 7 } as Product]}
      money={(n) => `${n.toFixed(2).replace(".", ",")} €`}
      currency="EUR"
      removed={[]}
      onRemove={() => {}}
      onRestore={() => {}}
      compareInitially
    />
  ),
  recommendations: <MemoryRecommendations productId="p-lens" />,
  "placed card": placed("product-card"),
  "placed product": placed("product-summary"),
  "placed offer": placed("offer-bundle"),
  "product section": (
    <SiteRenderer
      page={page}
      language="de-DE"
      theme={{}}
      request={vi.fn()}
      channel="default"
      mainLocale="en-GB"
      products={[abroad]}
    />
  ),
};
const named = () =>
  [...document.body.textContent!.matchAll(/(\d+),00/g)].map(([, n]) => n);

describe("the price before the cart is the one the cart charges", () => {
  it.each([
    ["a booked room", offered([room]), "29"],
    [
      "a hired thing",
      offered([line("camera", "loan_and_return", camera.id)]),
      "39",
    ],
    ["a room with goods", offered([room, kit]), "39"],
    // The room is bought with one of the two, so the seat leaves a purchase in which nothing travels.
    ["a room with goods or a seat", offered([room, kit, seat], either), "29"],
    // Whoever takes this part cannot have the goods as well.
    [
      "one of two parts, the other one goods",
      offered([seat, kit, line("day", "reserve_window", camera.id)], {
        choices: [["kit", "day"]],
      }),
      "29",
    ],
    [
      "the goods of two parts",
      offered([seat, line("kit", "deliver", "CAM-1")], either),
      "39",
    ],
    [
      "a room with goods whatever is chosen",
      offered([room, kit, line("box", "deliver")], {
        choices: [["kit", "box"]],
      }),
      "39",
    ],
    // The shop says which lines are downloads; nobody asks for their products.
    [
      "a room with a download",
      offered([room, kit], {}, { digitalLines: ["kit:line"] }),
      "29",
    ],
  ])("%s", async (_, model, price) => {
    const request = shop(
      <>{places.card}</>,
      [{ id: camera.id, model: "hire", timed: true }],
      [model],
    );
    await screen.findByRole("link", { name: /Zeit wählen/ });
    expect(named()).toEqual([price]);
    expect(request).toHaveBeenCalledTimes(1);
  });

  it.each(Object.entries(places))("in the %s", async (_, place) => {
    if (place === places.recommendations)
      vi.mocked(fetch).mockResolvedValue(Response.json({ elements: [abroad] }));
    const request = shop(
      place,
      [{ id: camera.id, model: "hire", timed: true }],
      [offered([room])],
    );
    await waitFor(() => expect(named()).toContain("29"));
    // The product the shop sells by itself keeps its own price.
    expect(named().filter((price) => price === "39")).toHaveLength(
      place === places["comparison and the cards below it"] ? 2 : 0,
    );
    expect(request).toHaveBeenCalledTimes(1);
  });
});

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
