/** Rendered product page preserves gallery, variant, tier-price, rich content and review workflows. */
import {
  configure,
  render,
  screen,
  waitFor,
  fireEvent,
  act,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { useState } from "react";
import { useStorefrontActions } from "../../src/storefront/shell/useStorefrontActions";
import ProductPage from "../../../components/catalog/ui/storefront/catalog/ProductPage";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import { cart, detail, product } from "./fixtures";
import type { Detail } from "../../src/shared/api/shop-api";
// Each wait below ends with the state it names. The limits only end the wait for a page that never gets there.
configure({ asyncUtilTimeout: 30_000 });
vi.setConfig({ testTimeout: 60_000 });
/** The page names itself after it is drawn. */
const titled = (title: string) =>
  waitFor(() => expect(document.title).toBe(title));

it.each(["open", "completed"])(
  "keeps a saved configuration visible when repricing a %s cart",
  async (status) => {
    let configured = false;
    let finishRefresh: (() => void) | undefined;
    const normal = fixture(detail);
    const refreshed = fixture({
      ...detail,
      product: { ...product, description: "Refreshed context price" },
    });
    vi.stubGlobal(
      "fetch",
      vi.fn(async (path: string) => {
        if (configured && path === "/store-api/product/lamp") {
          return new Promise((resolve) => {
            finishRefresh = async () => resolve(await refreshed(path));
          });
        }
        const result =
          path === "/store-api/countries"
            ? { countries: [], mainLocale: "en-GB" }
            : path === "/store-api/apps/slots"
              ? {
                  slots: [
                    {
                      app: "engraving",
                      version: "1.0.0",
                      slot: { component: "product-configuration" },
                      configuration: {
                        inputField: "text",
                        label: { en: "Engraving" },
                        hint: { en: "Choose your text" },
                      },
                    },
                  ],
                }
              : path === "/store-api/checkout/cart"
                ? { ...cart, token: "next-cart", revision: 0 }
                : path === "/store-api/apps/engraving/configure"
                  ? ((configured = true),
                    {
                      ...cart,
                      token: status === "completed" ? "next-cart" : cart.token,
                      revision: 2,
                    })
                  : undefined;
        return result
          ? { ok: true, status: 200, json: async () => result }
          : configured
            ? refreshed(path)
            : normal(path);
      }),
    );
    function Purchase() {
      const [current, setCurrent] = useState({ ...cart, status });
      const actions = useStorefrontActions(
        current,
        setCurrent,
        () => {},
        "test",
        "test",
        "en-GB",
      );
      return (
        <>
          <button
            onClick={() =>
              setCurrent((value) => ({
                ...value,
                token: "other-buyer",
                customerId: "other-buyer",
              }))
            }
          >
            Switch buyer
          </button>
          <ProductPage
            id="lamp"
            cart={current}
            onAdd={() => {}}
            onConfigure={actions.configureProduct}
          />
        </>
      );
    }
    render(<Purchase />, { wrapper: LocaleProvider });
    const user = userEvent.setup();
    await user.type(
      await screen.findByRole("textbox", { name: "Engraving" }),
      "Made for you",
    );
    await user.click(screen.getByRole("button", { name: "Review & save" }));
    await waitFor(() => expect(finishRefresh).toBeDefined());
    await act(async () => {
      finishRefresh!();
    });
    await screen.findByText("Refreshed context price", {
      selector: ".vy-sf-description",
    });
    expect(screen.getByRole("textbox", { name: "Engraving" })).toHaveValue(
      "Made for you",
    );
    expect(screen.getByRole("status")).toHaveTextContent(/saved/i);
    await user.click(screen.getByRole("button", { name: "Switch buyer" }));
    await waitFor(() =>
      expect(
        screen.queryByRole("textbox", { name: "Engraving" }),
      ).not.toBeInTheDocument(),
    );
    await act(async () => {
      finishRefresh!();
    });
    expect(
      await screen.findByRole("textbox", { name: "Engraving" }),
    ).toHaveValue("");
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  },
);
function fixture(data: Detail) {
  return vi.fn(async (path: string) => {
    const value = path.endsWith("/attachments")
      ? { elements: [] }
      : path.includes("/recommendations/")
        ? {
            elements: [
              {
                id: "fixture-cross",
                name: "Fixture recommendation",
                price: 12,
              },
            ],
          }
        : path === "/store-api/apps/slots"
          ? { slots: [] }
          : path === "/store-api/product/fixture-cross"
            ? {
                ...data,
                product: {
                  ...data.product,
                  id: "fixture-cross",
                  name: "Manual recommendation",
                  extra: {},
                },
              }
            : path.endsWith("/reviews")
              ? { id: "review-fixture" }
              : path.startsWith("/store-api/product/")
                ? data
                : undefined;
    if (!value) throw new Error(`Unspecified product fixture: ${path}`);
    return { ok: true, status: 200, json: async () => value };
  });
}
it("switches gallery/variants, applies normalized quantity and displays authoritative tier price", async () => {
  const data: Detail = {
    ...detail,
    product: {
      ...product,
      stock: 20,
      min_purchase: 2,
      purchase_steps: 2,
      max_purchase: 10,
      media: [
        ...product.media,
        { id: "rear", view: "back", url: "/rear-fixture.svg" },
      ],
      extra: {
        seo: {
          en: {
            title: "Fixture SEO title",
            description: "Fixture SEO description",
            slug: "fixture-lamp",
          },
        },
        specifications: { en: { wattage: "15 W" } },
        crossSelling: ["fixture-cross"],
      },
    },
    variants: [
      product,
      { ...product, id: "red-lamp", options: { color: "red" } },
    ],
    calculatedPrices: [
      detail.calculatedPrices[0],
      {
        quantity: 4,
        price: {
          unitPrice: 40,
          totalPrice: 160,
          listPrice: { price: 50, percentage: 20 },
        },
        discountPercent: 20,
      },
    ],
  };
  vi.stubGlobal("fetch", fixture(data));
  const onAdd = vi.fn();
  render(
    <ProductPage id="lamp" cart={cart} onAdd={onAdd} onConfigure={vi.fn()} />,
    { wrapper: LocaleProvider },
  );
  await screen.findByRole("heading", { name: "Unit lamp", level: 1 });
  // SEO is applied by a post-render effect; heading presence alone is not a
  // synchronization point on slower CI runners.
  await titled("Fixture SEO title");
  expect(screen.getByText("15 W")).toBeInTheDocument();
  expect(await screen.findByText("Fixture recommendation")).toBeInTheDocument();
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: "Back to collection" }));
  expect(document.querySelector(".gallery-main img")).toHaveAttribute(
    "src",
    "/rear-fixture.svg",
  );
  const quantity = screen.getByRole("spinbutton");
  fireEvent.change(quantity, { target: { value: "5" } });
  fireEvent.blur(quantity);
  expect(quantity).toHaveValue(4);
  expect(document.querySelector(".vy-sf-price strong")).toHaveTextContent(
    "€40.00",
  );
  await user.click(screen.getByRole("button", { name: /Add to/i }));
  expect(onAdd).toHaveBeenCalledWith("lamp", 4);
  await user.click(screen.getByRole("button", { name: "red" }));
  expect(location.pathname).toBe("/products/red-lamp");
});
it("submits a review using checkout identity and confirms pending moderation", async () => {
  const fetcher = fixture(detail);
  vi.stubGlobal("fetch", fetcher);
  render(
    <ProductPage
      id="lamp"
      cart={cart}
      onAdd={() => {}}
      onConfigure={vi.fn()}
    />,
    { wrapper: LocaleProvider },
  );
  await screen.findByRole("heading", { name: "Unit lamp", level: 1 });
  const user = userEvent.setup();
  await user.type(screen.getByLabelText("Your name"), "Fixture author");
  await user.type(
    screen.getByLabelText("Title", { exact: true }),
    "Fixture review",
  );
  await user.type(
    screen.getByLabelText("Your experience"),
    "Useful fixture lamp",
  );
  await user.click(screen.getByRole("button", { name: /Submit review/i }));
  await waitFor(() =>
    expect(screen.queryByLabelText("Your experience")).not.toBeInTheDocument(),
  );
  expect(
    fetcher.mock.calls.some(
      ([path]) => path === "/store-api/product/lamp/reviews",
    ),
  ).toBe(true);
});
it("reports a failed detail load instead of rendering purchase controls", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn().mockRejectedValue(new Error("Product unavailable")),
  );
  render(
    <ProductPage
      id="lamp"
      cart={cart}
      onAdd={() => {}}
      onConfigure={vi.fn()}
    />,
    { wrapper: LocaleProvider },
  );
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Product unavailable",
  );
  expect(screen.queryByRole("spinbutton")).not.toBeInTheDocument();
});

it("renders an honest empty gallery and merchant product number for a new product", async () => {
  vi.stubGlobal(
    "fetch",
    fixture({
      ...detail,
      product: { ...product, media: [], product_number: "STUDIO-001" },
    }),
  );
  const { container } = render(
    <ProductPage
      id="lamp"
      cart={cart}
      onAdd={() => {}}
      onConfigure={vi.fn()}
    />,
    { wrapper: LocaleProvider },
  );
  expect(
    await screen.findByRole("img", { name: "No image yet" }),
  ).toBeInTheDocument();
  expect(container.querySelector(".gallery-main img")).toBeNull();
  expect(screen.getByText("SKU STUDIO-001")).toBeInTheDocument();
  expect(container.querySelector(".gallery-main")).not.toHaveTextContent(
    "1 / 0",
  );
});

it.each([false, true])(
  "respects explicit blank rich content on the actual product page (%s)",
  async (blank) => {
    vi.stubGlobal(
      "fetch",
      fixture({
        ...detail,
        product: {
          ...product,
          description: "Short description retained",
          extra: { richDescription: blank ? { en: [] } : {} },
        },
      }),
    );
    const { container } = render(
      <ProductPage
        id="lamp"
        cart={cart}
        onAdd={() => {}}
        onConfigure={vi.fn()}
      />,
      { wrapper: LocaleProvider },
    );
    await screen.findByRole("heading", { name: "Unit lamp", level: 1 });
    const description = container.querySelector(
      ".pdp-details > section:first-child",
    )!;
    expect(
      description.textContent?.includes("Short description retained"),
    ).toBe(!blank);
  },
);

it("replaces metadata when navigating to a product without SEO and preserves deliberate blanks", async () => {
  vi.stubGlobal(
    "fetch",
    fixture({
      ...detail,
      product: {
        ...product,
        extra: {
          seo: {
            "en-GB": {
              title: "First SEO title",
              description: "First SEO description",
              slug: "",
            },
          },
        },
      },
    }),
  );
  const view = (id: string) => (
    <LocaleProvider>
      <ProductPage id={id} cart={cart} onAdd={() => {}} onConfigure={vi.fn()} />
    </LocaleProvider>
  );
  const { rerender } = render(view("lamp"));
  await screen.findByRole("heading", { name: "Unit lamp", level: 1 });
  await titled("First SEO title");
  vi.stubGlobal(
    "fetch",
    fixture({
      ...detail,
      product: {
        ...product,
        id: "second",
        name: "Second product",
        description: "Second description",
        extra: {},
      },
    }),
  );
  rerender(view("second"));
  await screen.findByRole("heading", { name: "Second product", level: 1 });
  await titled("Second product");
  expect(document.querySelector('meta[name="description"]')).toHaveAttribute(
    "content",
    "Second description",
  );
  vi.stubGlobal(
    "fetch",
    fixture({
      ...detail,
      product: {
        ...product,
        id: "third",
        name: "Third product",
        extra: { seo: { "en-GB": { title: "", description: "", slug: "" } } },
      },
    }),
  );
  rerender(view("third"));
  await screen.findByRole("heading", { name: "Third product", level: 1 });
  await titled("");
  expect(document.querySelector('meta[name="description"]')).toHaveAttribute(
    "content",
    "",
  );
});

it("renders the effective regional specification instead of a legacy English map", async () => {
  vi.stubGlobal(
    "fetch",
    fixture({
      ...detail,
      product: {
        ...product,
        extra: {
          specifications: {
            en: { Material: "Legacy oak" },
            "en-GB": { Material: "Regional oak" },
          },
        },
      },
    }),
  );
  render(
    <ProductPage
      id="lamp"
      cart={cart}
      onAdd={() => {}}
      onConfigure={vi.fn()}
    />,
    { wrapper: LocaleProvider },
  );
  expect(await screen.findByText("Regional oak")).toBeVisible();
  expect(screen.queryByText("Legacy oak")).not.toBeInTheDocument();
});
