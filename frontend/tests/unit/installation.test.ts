/** The interface knows only addresses its server names: host entries, shop links and handbook links follow them. */
import { afterEach, expect, it, vi } from "vitest";
import {
  documentation,
  hostEntry,
  installation,
} from "../../src/shared/api/installation";
import {
  hostnameShop,
  shopScope,
  storefrontURL,
} from "../../src/shared/api/shop-scope";
import { channelUrl } from "../../../components/marketing/ui/admin/channels/channel-model";
import { HOSTED, nameInstallation } from "./installation-fixture";

afterEach(() => vi.unstubAllGlobals());
const at = (href: string) => {
  const { hostname, origin, search, hash } = new URL(href);
  vi.stubGlobal("location", { href, hostname, origin, search, hash });
};
it.each([
  "shop.veyndo.ai",
  "studio.example.test",
  "app.veyndo.ai",
  "192.0.2.7",
])("treats %s as a shop of its own origin when nothing is named", (host) => {
  at(`https://${host}/?shop=my-shop`);
  expect(installation()).toEqual({});
  expect(hostEntry(host)).toBe("shop");
  expect(hostnameShop()).toBeUndefined();
  expect(shopScope()).toBe("my-shop");
  expect(storefrontURL("other")).toBe("/?shop=other");
  expect(storefrontURL("other", true)).toBe("/?shop=other#merchant");
});
it("opens the directory, the console or a shop by the named hosts", () => {
  nameInstallation(HOSTED);
  expect(hostEntry("admin.shops.example.test")).toBe("directory");
  for (const host of [
    "shops.example.test",
    "studio.example.test",
    "service.host.test",
  ])
    expect(hostEntry(host)).toBe("console");
  for (const host of ["my-shop.shops.example.test", "127.0.0.1", "localhost"])
    expect(hostEntry(host)).toBe("shop");
});
it("opens the console on a public host that has no domain for shops", () => {
  nameInstallation({ studioOrigin: "https://app.example.test" });
  expect(hostEntry("app.example.test")).toBe("console");
  expect(hostEntry("other.example.test")).toBe("shop");
  nameInstallation({ studioOrigin: "http://localhost:8787" });
  expect(hostEntry("localhost")).toBe("shop");
});
it("links shops, channels and Studio below the named addresses", () => {
  nameInstallation(HOSTED);
  at("https://studio.example.test/?shop=my-shop");
  expect(storefrontURL("other")).toBe("https://other.shops.example.test/");
  expect(channelUrl("other", "b2b")).toBe("/?shop=other&channel=b2b#");
  at("https://my-shop.shops.example.test/");
  expect(shopScope()).toBe("my-shop");
  expect(storefrontURL("other", true)).toBe(
    "https://studio.example.test/?shop=other#merchant",
  );
  expect(channelUrl("other", "b2b")).toBe(
    "https://studio.example.test/?shop=other&channel=b2b#",
  );
});
it("reads the handbook of the installation, else the source repository", () => {
  expect(documentation("service-integrations", "slack")).toMatch(
    /\/blob\/main\/docs\/service-integrations\.md#slack$/,
  );
  nameInstallation({ documentationUrl: "https://docs.example.test/handbook" });
  expect(documentation()).toBe("https://docs.example.test/handbook/");
  expect(documentation("service-integrations", "slack")).toBe(
    "https://docs.example.test/handbook/service-integrations.html#slack",
  );
});
