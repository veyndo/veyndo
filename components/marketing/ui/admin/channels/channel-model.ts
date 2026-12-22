/** Existing sales-channel contract and safe storefront URLs; independent tenants remain a separate concept. */
import {
  installation,
  publicHost,
} from "../../../../../frontend/src/shared/api/installation";
import { storefrontURL } from "../../../../../frontend/src/shared/api/shop-scope";
export type Channel = {
  id: string;
  revision: number;
  data: {
    name: Record<string, string>;
    kind: "storefront" | "headless" | "pos" | "marketplace";
    pos?: {
      country: string;
      columns: number;
      compact: boolean;
      receiptMessage: Record<string, string>;
    };
    active: boolean;
    visibility?: "public" | "private";
    locales: string[];
    productIds: string[];
    navigationCategoryId?: string | null;
  };
};
export const freshChannel = (mainLocale: string): Channel => ({
  id: `shop_${crypto.randomUUID().replaceAll("-", "").slice(0, 12)}`,
  revision: 0,
  data: {
    name: {},
    kind: "storefront",
    active: true,
    locales: [mainLocale],
    productIds: [],
    navigationCategoryId: null,
  },
});
export function posUrl(shop: string, channel: string) {
  return `/?shop=${encodeURIComponent(shop)}&studio=pos&posMode=focus&posChannel=${encodeURIComponent(channel)}#merchant`;
}
export function channelUrl(shop: string, channel: string) {
  const publicOrigin =
    (publicHost(location.hostname) && installation().studioOrigin) ||
    location.origin;
  const url = new URL(
    channel === "default"
      ? storefrontURL(shop)
      : `/?shop=${encodeURIComponent(shop)}`,
    channel === "default" ? location.origin : publicOrigin,
  );
  url.searchParams.set("channel", channel);
  return url.origin === location.origin
    ? `${url.pathname}${url.search}#`
    : `${url.href}#`;
}
