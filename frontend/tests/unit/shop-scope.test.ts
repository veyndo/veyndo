/** Legacy bookmarks upgrade to DNS-bound tenants; protected/staging/login locations remain on their origin. */
import { beforeEach, expect, it } from "vitest";
import {
  canonicalShopURL,
  validShopId,
  shopScope,
} from "../../src/shared/api/shop-scope";
import { HOSTED, nameInstallation } from "./installation-fixture";
beforeEach(() => nameInstallation(HOSTED));
it("upgrades the storefront and preserves product, language and tracking context", () => {
  expect(
    canonicalShopURL(
      new URL(
        "https://studio.example.test/?shop=release-check-20261006&lang=de-DE#product/lamp",
      ),
    ),
  ).toBe(
    "https://release-check-20261006.shops.example.test/?lang=de-DE#product/lamp",
  );
});
it.each(["#merchant", "#login", "#platform", "#studio-content"])(
  "keeps protected %s on shared login origin",
  (hash) => {
    expect(
      canonicalShopURL(
        new URL(`https://studio.example.test/?shop=my-shop${hash}`),
      ),
    ).toBeUndefined();
  },
);
it.each([
  "https://studio.example.test/?shop=my-shop&sandbox=1",
  "https://studio.example.test/?shop=my-shop&preview=1",
  "https://studio.example.test/?shop=my-shop&studio=developers#merchant",
  "http://127.0.0.1:8787/?shop=my-shop",
  "https://my-shop.shops.example.test/",
  "https://admin.shops.example.test/",
])("does not move %s", (url) =>
  expect(canonicalShopURL(new URL(url))).toBeUndefined(),
);
it.each([
  "admin",
  "app",
  "api",
  "mail",
  "www",
  "-abc",
  "abc-",
  "abc.def",
  "a",
  "a".repeat(49),
])("rejects non-shop hostname %s", (id) => expect(validShopId(id)).toBe(false));
it("retains local scope and permits DNS-safe IDs", () => {
  expect(shopScope()).toBe("unit-shop");
  expect(validShopId("my-shop-2026")).toBe(true);
});

it("drops stale Studio context on a legacy product bookmark", () => {
  expect(
    canonicalShopURL(
      new URL(
        "https://studio.example.test/?shop=sth-test&studio=productData#product/chair",
      ),
    ),
  ).toBe("https://sth-test.shops.example.test/#product/chair");
});
it("reserves the experience service hostname", () =>
  expect(validShopId("experience")).toBe(false));

it("canonicalizes clean product routes with stale Studio context", () =>
  expect(
    canonicalShopURL(
      new URL(
        "https://studio.example.test/products/chair?shop=sth-test&studio=productData",
      ),
    ),
  ).toBe("https://sth-test.shops.example.test/products/chair"));
it("moves nothing on an installation without shop hosts", () => {
  nameInstallation({ studioOrigin: "https://studio.example.test" });
  expect(
    canonicalShopURL(new URL("https://studio.example.test/?shop=my-shop")),
  ).toBeUndefined();
});
