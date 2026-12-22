/** External experiences must retain the Core checkout through transfer, payment and receipt. */
import { expect, it } from "vitest";
import { canonicalShopURL } from "../../src/shared/api/shop-scope";
import { HOSTED, nameInstallation } from "./installation-fixture";

it("keeps checkout and legacy transfer destinations on the shared commerce host", () => {
  nameInstallation(HOSTED);
  for (const hash of [
    "#checkout/ticket",
    "#",
    "#payment/attempt",
    "#order-confirmed",
  ]) {
    expect(
      canonicalShopURL(
        new URL(
          `https://studio.example.test/checkout?shop=merchant-shop&channel=default${hash}`,
        ),
      ),
    ).toBeUndefined();
  }
  expect(
    canonicalShopURL(
      new URL(
        "https://studio.example.test/?shop=merchant-shop#checkout/legacy",
      ),
    ),
  ).toBeUndefined();
  expect(
    canonicalShopURL(
      new URL("https://studio.example.test/?shop=merchant-shop#product/tee"),
    ),
  ).toBe("https://merchant-shop.shops.example.test/#product/tee");
});
