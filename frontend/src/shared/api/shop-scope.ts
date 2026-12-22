/** Canonical shop hosts; Studio identity remains on the shared origin. Reserved service hosts never become tenant IDs. */
import { installation, publicHost, studioHost } from "./installation";
const reserved = [
  "app",
  "www",
  "admin",
  "api",
  "platform",
  "mail",
  "experience",
];
export function validShopId(id: string): boolean {
  return /^[a-z0-9][a-z0-9-]{0,46}[a-z0-9]$/.test(id) && !reserved.includes(id);
}
export function hostnameShop(): string | undefined {
  const host = location.hostname;
  const { shopDomain } = installation();
  if (!shopDomain || !host.endsWith(`.${shopDomain}`)) return undefined;
  const shop = host.slice(0, -shopDomain.length - 1);
  return validShopId(shop) ? shop : undefined;
}
export function shopScope(): string {
  return (
    hostnameShop() ??
    new URLSearchParams(location.search).get("shop") ??
    "nord-atelier"
  );
}
export function storefrontURL(id: string, studio = false): string {
  const { shopDomain, studioOrigin } = installation();
  const path = `/?shop=${encodeURIComponent(id)}${studio ? "#merchant" : ""}`;
  if (!publicHost(location.hostname) || !validShopId(id)) return path;
  return studio
    ? `${studioOrigin ?? ""}${path}`
    : `https://${id}.${shopDomain}/`;
}
/** Upgrade legacy shared-origin storefront bookmarks without moving login, Studio or private staging sessions. */
export function canonicalShopURL(url: URL): string | undefined {
  // The shared checkout consumes a single-use transfer, then retains this path
  // through payment and receipt. A mounted Storyfront must not capture it.
  if (url.pathname === "/checkout" || url.hash.startsWith("#checkout/")) return;
  const { shopDomain } = installation();
  if (
    !shopDomain ||
    ![studioHost(), shopDomain, `www.${shopDomain}`].includes(url.host)
  )
    return;
  const id = url.searchParams.get("shop");
  if (
    !id ||
    !validShopId(id) ||
    url.searchParams.has("sandbox") ||
    url.searchParams.has("preview") ||
    ["#merchant", "#studio-content", "#login", "#platform"].includes(url.hash)
  )
    return;
  const target = new URL(url.href);
  target.hostname = `${id}.${shopDomain}`;
  target.searchParams.delete("shop");
  target.searchParams.delete("studio");
  return target.href;
}
