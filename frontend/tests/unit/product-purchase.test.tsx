/** Regression: variant labels must preserve apparel sizes and explicit product units. */
import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import ProductPurchase, {
  type ProductPurchaseProps,
} from "../../../components/catalog/ui/storefront/catalog/ProductPurchase";
function purchase(size: string, more: Partial<ProductPurchaseProps> = {}) {
  const noop = vi.fn();
  const product = {
    id: "coat",
    name: "Coat",
    category: "outerwear",
    description: "",
    options: { size },
    stock: 30,
    min_purchase: 1,
    purchase_steps: 1,
  };
  const props = {
    s: (key: string) => key,
    p: product,
    data: {
      reviews: { average: 0, count: 0 },
      variants: [{ ...product, id: "coat", options: { size } }],
      variantsPagination: {},
      calculatedPrices: [],
      taxStatus: "gross",
    },
    money: (n: number) => String(n),
    tier: { quantity: 1, price: { unitPrice: 249 }, discountPercent: 0 },
    groups: ["size"],
    variantsLoading: false,
    detailRequest: { current: 1 },
    setVariantsLoading: noop,
    id: "coat",
    setData: noop,
    setError: noop,
    onCart: noop,
    quantity: 1,
    setQuantity: noop,
    effective: 1,
    onAdd: noop,
    ...more,
  } as unknown as ProductPurchaseProps;
  render(<ProductPurchase {...props} />);
}
vi.mock("../../src/shared/apps/AppSlot", () => ({ default: () => null }));
vi.mock("../../src/shared/apps/AppSurfaces", () => ({
  AppSurfaceSlot: () => null,
}));
test.each(["M", "42", "350 ml"])(
  "renders %s without inventing a unit",
  (size) => {
    purchase(size);
    expect(screen.getByRole("button", { name: size })).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: size + " ml" }),
    ).not.toBeInTheDocument();
  },
);

test("a click without a cart is passed on and keeps the button busy until it is carried out", async () => {
  let done!: () => void;
  const onAdd = vi.fn(() => new Promise<void>((next) => (done = next)));
  purchase("M", { cart: undefined, onAdd });
  const button = screen.getByRole("button", { name: "In den Warenkorb" });
  fireEvent.click(button);
  expect(onAdd).toHaveBeenCalledWith("coat", 1);
  expect(button).toHaveAttribute("aria-busy", "true");
  expect(button).toBeDisabled();
  await act(async () => done());
  expect(button).toBeEnabled();
  expect(button).not.toHaveAttribute("aria-busy");
});
test("the quantity field names the stock as its limit", () => {
  purchase("M");
  expect(screen.getByRole("spinbutton")).toHaveAttribute("max", "30");
});
