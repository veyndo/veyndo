/** Stable, collision-free product addresses: SKU identity plus the inherited localized SEO slug. */
import {
  productPath,
  productSeoFields,
} from "../../../../../frontend/src/shared/content/product-seo";
import {
  getContentLocale,
  type Product,
} from "../../../../../frontend/src/shared/api/shop-api";
import {
  canonicalShopURL,
  hostnameShop,
  shopScope,
} from "../../../../../frontend/src/shared/api/shop-scope";
export function productURL(product: Pick<Product, "id" | "extra">): string {
  const locale = getContentLocale();
  const { slug } = productSeoFields(product.extra?.seo, locale);
  const query = new URLSearchParams(location.search);
  query.delete("studio");
  if (!hostnameShop()) query.set("shop", shopScope());
  query.set("language", locale);
  const path = productPath(product.id, slug);
  return `${path}?${query}`;
}
export function routeProductId(url: URL): string {
  try {
    if (url.hash.startsWith("#product/"))
      return decodeURIComponent(url.hash.slice(9));
    if (url.hash && url.hash !== "#") return "";
    const match = /^\/products\/([^/]+)(?:\/[^/]+)?\/?$/.exec(url.pathname);
    return match ? decodeURIComponent(match[1]) : "";
  } catch {
    return "";
  }
}
export function collectionURL(): string {
  return `/${location.search}#`;
}
/** The page of the shop that sells this business model. */
export const offerURL = (model: string) =>
  `${collectionURL()}commerce-flow/${encodeURIComponent(model)}`;
/** Leave shared checkout for the actual hosted shop, or retain local SPA navigation. */
export function returnToCollection(): void {
  const path = collectionURL();
  const hosted = canonicalShopURL(new URL(path, location.href));
  if (hosted) {
    location.assign(hosted);
    return;
  }
  history.pushState(null, "", path);
  window.dispatchEvent(new PopStateEvent("popstate"));
}
