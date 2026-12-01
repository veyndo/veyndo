/** Feed editor helpers send missing optional texts as absent, name channels per language, and show every server finding in the reader's language. */
import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import {
  channelName,
  cleaned,
  draftFeed,
} from "../../../components/catalog/ui/admin/catalog/feeds-model";
import { findingKey } from "../../../components/catalog/ui/admin/catalog/feeds-i18n";
import FeedItems from "../../../components/catalog/ui/admin/catalog/FeedItems";
import { LocaleScope } from "../../src/shared/i18n/i18n";

const shop = {
  channels: [{ id: "web", name: { "de-DE": "Webshop", "en-GB": "Web shop" } }],
  currencies: ["EUR"],
  locales: ["en-GB", "de-DE"],
  surfaces: ["google_merchant", "meta_catalog", "openai_feed"],
};

it("drafts a paused feed and cleans optional texts before saving", () => {
  const feed = draftFeed(shop);
  expect(feed).toMatchObject({ channelId: "web", enabled: false });
  expect(feed.config.schedule).toEqual({
    deltaMinutes: 15,
    fullHours: 24,
    push: false,
  });
  const out = cleaned({
    ...feed.config,
    country: " de ",
    shopUrl: "https://shop.example.test/",
    mapping: { condition: "new", defaultBrand: "  " },
    seller: { name: "Shop", privacyPolicy: "" },
  });
  expect(out.country).toBe("DE");
  expect(out.shopUrl).toBe("https://shop.example.test");
  expect(out.mapping.defaultBrand).toBeNull();
  expect(out.seller.privacyPolicy).toBeNull();
  expect(channelName(shop.channels[0].name, "web", "de-DE")).toBe("Webshop");
  expect(channelName(null, "web", "de-DE")).toBe("web");
});

it("maps known finding codes to vocabulary and unknown surface codes to one label", () => {
  expect(findingKey("gtin_invalid")).toBe("error_gtin_invalid");
  expect(findingKey("missing_google_product_category")).toBe("error_unknown");
});

it("previews items with localized findings and stores a product decision", async () => {
  const request = vi.fn(async (path: string, body?: unknown) => {
    if (path.includes("/items"))
      return {
        items: [
          {
            itemId: "lamp",
            productId: "lamp",
            valid: false,
            item: {
              title: "Lampe",
              price: { amount: "19.50", currency: "EUR" },
              availability: "in_stock",
              enableSearch: true,
              enableCheckout: false,
            },
            errors: [{ code: "gtin_invalid", severity: "error" }],
            mappedErrors: [],
            issues: [
              {
                code: "missing_google_product_category",
                severity: "error",
                message: "Missing value",
              },
            ],
          },
        ],
        nextCursor: null,
      };
    if (path.includes("/products") && body) return { saved: 1 };
    return { decisions: [] };
  });
  render(
    <LocaleScope locale="de-DE">
      <FeedItems
        request={request}
        feedId="feed-1"
        canWrite
        onSuggested={() => {}}
      />
    </LocaleScope>,
  );
  expect(
    await screen.findByText("GTIN-Prüfziffer ist falsch"),
  ).toBeInTheDocument();
  expect(screen.getByText("Missing value")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("checkbox", { name: "Im Feed" }));
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/feeds/feed-1/products",
      {
        decisions: [
          expect.objectContaining({ productId: "lamp", included: false }),
        ],
      },
      "PUT",
    ),
  );
});
