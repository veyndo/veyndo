/** `<veyndo-commerce-flow>` on another website: required attributes, live offer, guest cart, reservation and the way to the shop's own checkout. */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, waitFor, within } from "@testing-library/react";
import { registerFlowElement } from "../../src/storefront/embed/flow-element";
import {
  shopLanguage,
  shopOrigin,
} from "../../src/storefront/embed/shop-client";

const SHOP = "https://shop.example.test";
const slot = {
  id: "mon",
  label: "Monday",
  startsAt: 1_800_000_000,
  endsAt: 1_800_086_400,
};
const models = [
  {
    id: "studio-day",
    version: "1.0.0",
    title: "Studio day",
    capabilities: [],
    parameters: { slots: [slot], priceProducts: { room: "p-room" } },
    offerPlan: {
      authority: "declared_model",
      lines: [
        {
          lineId: "room",
          commitment: "reserve_window",
          charge: "once",
          resourceType: "capacity_window",
          resourceKey: "studio-room",
          requiresSlot: true,
        },
      ],
    },
  },
];
const steps = ["cart.create", "commerce.eis.request_quote"];
const cart = {
  token: "cart-token",
  revision: 3,
  lineItems: [
    {
      id: "p-room",
      label: "Studio room",
      quantity: 1,
      minPurchase: 1,
      purchaseSteps: 1,
      price: { unitPrice: 418, totalPrice: 418 },
    },
  ],
  shippingCosts: { totalPrice: 0 },
  price: { currency: "EUR", totalPrice: 418, taxStatus: "gross" },
};
type Call = { url: string; body: any; headers: Headers; init: RequestInit };
let calls: Call[];
let answers: Record<string, unknown>;
const open = vi.fn();
const sent = (path: string) => calls.filter((c) => c.url === SHOP + path);

registerFlowElement(SHOP, customElements, open);

beforeEach(() => {
  calls = [];
  open.mockReset();
  answers = {
    "/store-api/context": {
      availableLocales: ["en-GB", "de-DE"],
      mainLocale: "en-GB",
    },
    "/store-api/commerce/models": { models },
    "/store-api/commerce/tasks/studio-day": {
      blocks: steps.map((operation, slotIndex) => ({
        blockId: `b${slotIndex}`,
        taskId: "do",
        pattern: slotIndex ? "valuation" : "settlement",
        operation,
        slotIndex,
      })),
    },
    "/store-api/product": {
      elements: [
        {
          id: "p-room",
          product_number: "ROOM",
          name: "Studio room",
          price: 418,
          currency: "EUR",
        },
      ],
    },
    "/store-api/commerce/capacity/studio-room": {
      pool: { totalCapacity: 3, unit: "room" },
      allocations: [
        { startsAt: slot.startsAt, endsAt: slot.endsAt, quantity: 1 },
      ],
    },
    "/store-api/commerce/capacity/reserve": { id: "alloc-1" },
    "/store-api/commerce/capacity/release": { id: "alloc-1", released: true },
    "/store-api/checkout/cart": { token: "cart-token" },
    "/store-api/checkout/cart/line-item": cart,
    "/store-api/checkout/handoff": {
      checkoutPath: "/checkout?shop=demo#checkout/ticket",
    },
  };
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit = {}) => {
      calls.push({
        url,
        init,
        headers: new Headers(init.headers),
        body: init.body && JSON.parse(String(init.body)),
      });
      // As the shop: it answers only in a language it speaks.
      const spoken = new Headers(init.headers).get("x-commerce-locale");
      if (spoken && !["en-GB", "de-DE"].includes(spoken))
        return Response.json(
          { errors: [{ detail: "Language unavailable" }] },
          { status: 400 },
        );
      const answer = answers[url.replace(SHOP, "")];
      const refused = (answer as { refused?: object } | undefined)?.refused;
      if (refused) return Response.json({ errors: [refused] }, { status: 409 });
      return answer
        ? Response.json(answer)
        : Response.json({ errors: [{ detail: "Not here" }] }, { status: 404 });
    }),
  );
});
afterEach(async () => {
  document.body.innerHTML = "";
  await new Promise((resolve) => setTimeout(resolve, 0));
  vi.unstubAllGlobals();
});

function embed(attributes: Record<string, string>) {
  const element = document.createElement("veyndo-commerce-flow");
  for (const [name, value] of Object.entries({
    locale: "en-GB",
    ...attributes,
  }))
    element.setAttribute(name, value);
  document.body.append(element);
  return element;
}
const offer = { tenant: "demo", profile: "studio-day" };

describe("<veyndo-commerce-flow>", () => {
  it.each([
    [{}, "tenant"],
    [{ tenant: "demo" }, "profile"],
    [{ profile: "studio-day" }, "tenant"],
    [{ tenant: "../demo", profile: "studio-day" }, "tenant"],
    [{ tenant: "demo", profile: ".." }, "profile"],
    [{ ...offer, shop: "javascript:alert(1)" }, "shop"],
    [{ ...offer, shop: "https://shop.example.test/path" }, "shop"],
  ])("names what is missing in %j and asks no shop", async (given, name) => {
    const element = embed(given);
    await waitFor(() =>
      expect(element).toHaveTextContent(
        `This offer cannot be shown: “${name}” is missing or not valid.`,
      ),
    );
    expect(element).toHaveAttribute("data-invalid");
    expect(calls).toEqual([]);
  });

  it("takes every offer ID the shop gives out in its tag", async () => {
    const element = embed({ tenant: "demo", profile: "_summer.sale-1" });
    await within(element).findByText("This offer is currently unavailable.");
    expect(element).not.toHaveAttribute("data-invalid");
  });

  it("shows the offer of the named shop once both attributes are there", async () => {
    const element = embed({ tenant: "demo" });
    await waitFor(() => expect(element).toHaveAttribute("data-invalid"));
    element.setAttribute("profile", "studio-day");
    await within(element).findByText("2 of 3 free");
    expect(element).not.toHaveAttribute("data-invalid");
    expect(within(element).getAllByText("€418.00").length).toBeGreaterThan(0);
    for (const call of calls) {
      expect(call.url.startsWith(SHOP)).toBe(true);
      expect(call.headers.get("x-tenant")).toBe("demo");
      expect(call.init.credentials).toBe("omit");
      expect(call.headers.has("authorization")).toBe(false);
    }
    // Looking at an offer opens no cart.
    expect(sent("/store-api/checkout/cart")).toEqual([]);
  });

  it.each([
    ["de", "de-DE", "2 von 3 frei"],
    ["fr-CA", "en-GB", "2 sur 3 libres"],
  ])(
    "reads the page's language %s from the shop in %s",
    async (page, shop, words) => {
      const element = embed({ ...offer, locale: page });
      await within(element).findByText(words);
      expect(sent("/store-api/context")).toHaveLength(1);
      expect(
        sent("/store-api/product")[0].headers.get("x-commerce-locale"),
      ).toBe(shop);
    },
  );

  it("reserves, fills one guest cart and leaves for the shop's own checkout", async () => {
    const element = embed(offer);
    const view = within(element);
    const heard = vi.fn();
    element.addEventListener("veyndo:checkout", (event) =>
      heard((event as CustomEvent).detail),
    );
    fireEvent.click(
      await view.findByRole("button", { name: "Reserve this time" }),
    );
    await view.findByText("Monday is reserved for you.");
    fireEvent.click(view.getByRole("button", { name: "Add to cart" }));
    const summary = await view.findByRole("region", { name: "Your order" });
    expect(summary).toHaveTextContent("Studio room");
    expect(summary).toHaveTextContent("€418.00");
    fireEvent.click(within(summary).getByRole("button", { name: /checkout/i }));
    const address = `${SHOP}/checkout?shop=demo#checkout/ticket`;
    await waitFor(() => expect(open).toHaveBeenCalledWith(address));
    expect(heard).toHaveBeenCalledWith({ address });
    // One cart carries the reservation, the lines and the handoff; reads never name it.
    expect(sent("/store-api/checkout/cart")).toHaveLength(1);
    expect(
      calls
        .filter((c) => c.headers.has("sw-context-token"))
        .map((c) => [c.url.replace(SHOP, ""), c.body]),
    ).toMatchObject([
      [
        "/store-api/commerce/capacity/reserve",
        {
          resourceKey: "studio-room",
          startsAt: slot.startsAt,
          endsAt: slot.endsAt,
          quantity: 1,
        },
      ],
      [
        "/store-api/checkout/cart/line-item",
        {
          items: [
            {
              referencedId: "p-room",
              offer: { subject: { id: "alloc:alloc-1" } },
            },
          ],
        },
      ],
      ["/store-api/checkout/handoff", { revision: 3 }],
    ]);
  });

  it("gives the time back to the shop when the guest reserves again, with the same cart", async () => {
    const element = embed(offer);
    const view = within(element);
    const reserve = async (times: number) => {
      fireEvent.click(
        await view.findByRole("button", { name: "Reserve this time" }),
      );
      await waitFor(() =>
        expect(sent("/store-api/commerce/capacity/reserve")).toHaveLength(
          times,
        ),
      );
      await view.findByText("Monday is reserved for you.");
    };
    await reserve(1);
    expect(sent("/store-api/commerce/capacity/release")).toEqual([]);
    await reserve(2);
    const [released, ...more] = sent("/store-api/commerce/capacity/release");
    expect(more).toEqual([]);
    expect(released.body).toEqual({ id: "alloc-1" });
    expect(released.headers.get("sw-context-token")).toBe("cart-token");
    expect(sent("/store-api/checkout/cart")).toHaveLength(1);
  });

  it("lets the host page open the checkout itself", async () => {
    const element = embed(offer);
    element.addEventListener("veyndo:checkout", (e) => e.preventDefault());
    fireEvent.click(
      await within(element).findByRole("button", {
        name: "Add to cart",
      }),
    );
    fireEvent.click(
      await within(element).findByRole("button", { name: /checkout/i }),
    );
    await waitFor(() =>
      expect(sent("/store-api/checkout/handoff")).toHaveLength(1),
    );
    await waitFor(() =>
      expect(
        within(element).queryByRole("button", { name: /checkout/i }),
      ).toBeNull(),
    );
    expect(open).not.toHaveBeenCalled();
  });

  it("leads a step that needs an account to the shop instead of trying it", async () => {
    // Without its product the offer has no price here; asking for one takes an account.
    answers["/store-api/product"] = { elements: [] };
    const element = embed({ ...offer, channel: "partner" });
    fireEvent.click(
      await within(element).findByRole("button", { name: "Ask for a quote" }),
    );
    const link = await within(element).findByRole("link", {
      name: "Open the shop",
    });
    expect(link).toHaveAttribute(
      "href",
      `${SHOP}/?shop=demo&channel=partner#commerce-flow/studio-day`,
    );
    expect(calls.some((c) => c.url.includes("/eis/"))).toBe(false);
    expect(element.textContent).not.toMatch(/Done:/);
  });

  it("says that the shop did not answer, sells no unknown offer and keeps a refused checkout open", async () => {
    delete answers["/store-api/commerce/models"];
    let element = embed(offer);
    await within(element).findByText(
      "This information cannot be loaded right now.",
    );
    element.remove();
    answers["/store-api/commerce/models"] = { models: [] };
    element = embed(offer);
    await within(element).findByText("This offer is currently unavailable.");
    expect(sent("/store-api/commerce/tasks/studio-day")).toEqual([]);
    element.remove();
    answers["/store-api/commerce/models"] = { models };
    delete answers["/store-api/checkout/handoff"];
    element = embed(offer);
    fireEvent.click(
      await within(element).findByRole("button", {
        name: "Add to cart",
      }),
    );
    fireEvent.click(
      await within(element).findByRole("button", { name: /checkout/i }),
    );
    await within(element).findByText("The checkout did not open: Not here");
    expect(open).not.toHaveBeenCalled();
  });

  it("says why the shop refuses the offer in the language of the page around it", async () => {
    answers["/store-api/checkout/handoff"] = {
      refused: { detail: "Insufficient stock" },
    };
    const element = embed({ ...offer, locale: "de" });
    fireEvent.click(
      await within(element).findByRole("button", {
        name: "In den Warenkorb",
      }),
    );
    fireEvent.click(
      await within(element).findByRole("button", { name: /kasse/i }),
    );
    await within(element).findByText(/Diese Menge ist nicht mehr verfügbar\./);
  });
});

it("accepts only a plain http(s) origin as the address of a shop", () => {
  expect(shopOrigin("https://shop.example.test")).toBe(SHOP);
  expect(shopOrigin("http://127.0.0.1:8787/")).toBe("http://127.0.0.1:8787");
  for (const refused of [
    "",
    "shop.example.test",
    "file:///tmp",
    "https://user@shop.example.test",
    "https://shop.example.test/a",
    "https://shop.example.test/?a=1",
  ])
    expect(shopOrigin(refused), refused).toBeUndefined();
});

it("speaks the shop's own locale, and its main language for one it does not have", () => {
  const shop = {
    availableLocales: ["es-ES", "en-GB", "en-US"],
    mainLocale: "es-ES",
  };
  expect(shopLanguage("en-us", shop)).toBe("en-US");
  expect(shopLanguage("en", shop)).toBe("en-GB");
  expect(shopLanguage("it-IT", shop)).toBe("es-ES");
  expect(shopLanguage("de", {})).toBeUndefined();
});
