/** Live offers on the business-model page, on placed site sections and in the designer preview: real records, exact products and pools, honest action results. */
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import ModularStorefrontPage from "../../src/storefront/shell/ModularStorefrontPage";
import { StorefrontContext } from "../../src/storefront/shell/StorefrontContext";
import StorefrontOffers from "../../src/storefront/shell/StorefrontOffers";
import {
  OfferSession,
  type BuyerCommerce,
} from "../../src/shared/commerce/offer-session";
import { summarizeOffer } from "../../src/shared/commerce/offer-summary";
import { OfferFlow } from "../../src/shared/commerce/offer-flow";
import { EntitlementPanel } from "../../src/shared/commerce/OfferPanels";
import { resetFallbackQueryCache } from "../../src/kit/query/hooks";
import { AppSurfaceProvider } from "../../src/shared/apps/AppSurfaces";
import { SitePart } from "../../../extensions/apps/site-builder/site-parts";
import Renderer from "../../../extensions/apps/site-builder/Renderer";
import {
  newPage,
  newBlock,
  type Block,
} from "../../../extensions/apps/site-builder/model";

vi.mock("../../src/shared/glass", () => ({ TrustedHostShell: () => null }));

type Line = {
  lineId: string;
  commitment: string;
  charge?: string;
  resourceType?: string;
  resourceKey?: string;
};
const model = (
  id: string,
  lines: Line[],
  parameters: Record<string, unknown> = {},
) => ({
  id,
  version: "1.0.0",
  title: `Offer ${id}`,
  source: "custom",
  parameters,
  offerPlan: {
    profileId: id,
    profileVersion: "1.0.0",
    authority: "declared_model",
    requiresCatalogProduct: false,
    lines: lines.map((line) => ({
      charge: "once",
      resourceType: "none",
      ...line,
    })),
  },
});
const starter = model("starter", [
  {
    lineId: "guide:goods",
    commitment: "deliver",
    resourceType: "catalog_product",
    resourceKey: "SKU-GUIDE",
  },
  {
    lineId: "kit:goods",
    commitment: "deliver",
    resourceType: "catalog_product",
    resourceKey: "SKU-KIT",
  },
  {
    lineId: "lesson:hour",
    commitment: "provide_service",
    charge: "milestone",
    resourceType: "service_milestone",
    resourceKey: "SKU-HOUR",
  },
  {
    lineId: "check:visit",
    commitment: "provide_service",
    charge: "milestone",
    resourceType: "service_milestone",
  },
]);
const chosen = {
  ...starter,
  offerPlan: {
    ...starter.offerPlan,
    choices: [["kit", "lesson"]],
    later: ["check"],
  },
};
/** An hour with a kit, which travels, or with a lesson, which does not. */
const visit = model("visit", [
  {
    lineId: "talk:hour",
    commitment: "provide_service",
    resourceType: "service_milestone",
    resourceKey: "SKU-GUIDE",
  },
  ...starter.offerPlan.lines.slice(1, 3),
]);
Object.assign(visit.offerPlan, { choices: [["kit", "lesson"]] });
/** The same offer made of several parts, which is ordered on its own. */
const visitDay = {
  ...visit,
  id: "visit-day",
  title: "Offer visit-day",
  parameters: {
    composedOf: { talk: {}, kit: {}, lesson: {} },
    priceProducts: {
      "talk:hour": "p-guide",
      "kit:goods": "p-kit",
      "lesson:hour": "p-hour",
    },
  },
};
/** The same offer as one part of another one: its lines and parts carry the name of that part. */
const inside = (name: string) => `course:${name}`;
const chosenInside = {
  ...chosen,
  id: "starter-day",
  title: "Offer starter-day",
  offerPlan: {
    ...chosen.offerPlan,
    profileId: "starter-day",
    lines: chosen.offerPlan.lines.map((line) => ({
      ...line,
      lineId: inside((line as { lineId?: string }).lineId ?? ""),
    })),
    choices: chosen.offerPlan.choices.map((group) => group.map(inside)),
    later: chosen.offerPlan.later.map(inside),
  },
};
/** A machine and the briefing on it, sold together; the plan says whether one booking stands for both. */
const briefed = (id: string, together: boolean) => {
  const lines = ["machine:loan", "briefing:hour"];
  const made = model(
    id,
    lines.map((lineId, i) => ({
      lineId,
      commitment: i ? "reserve_window" : "loan_and_return",
      resourceType: "capacity_window",
      resourceKey: "digger",
    })),
    {
      composedOf: { machine: {}, briefing: {} },
      priceProducts: { [lines[0]]: "p-digger", [lines[1]]: "p-briefing" },
      slots: [
        { id: "am", label: "Monday 09:00", startsAt: 100, endsAt: 200 },
        { id: "pm", label: "Monday 14:00", startsAt: 300, endsAt: 400 },
      ],
    },
  );
  return together
    ? { ...made, offerPlan: { ...made.offerPlan, sameBooking: [lines] } }
    : made;
};
const slot = { id: "am", label: "Monday 09:00", startsAt: 100, endsAt: 200 };
const models = [
  {
    ...model(
      "fleet",
      [
        {
          lineId: "truck",
          commitment: "reserve_window",
          resourceType: "capacity_window",
          resourceKey: "truck-pool",
        },
      ],
      { slots: [slot] },
    ),
    // The shop repriced this offer twice; the cart has to name the version on sale.
    offer: { id: "offer:fleet", version: 3 },
  },
  visit,
  visitDay,
  model("yard", [
    {
      lineId: "space",
      commitment: "reserve_window",
      resourceType: "capacity_window",
      resourceKey: "truck-pool",
    },
  ]),
  model("retail", [
    {
      lineId: "goods",
      commitment: "deliver",
      resourceType: "catalog_product",
      resourceKey: "SKU-9",
    },
  ]),
  model(
    "energy",
    [
      {
        lineId: "meter",
        commitment: "meter_usage",
        charge: "usage",
        resourceType: "meter",
      },
    ],
    { metering: { unit: "kWh", included: 10 } },
  ),
  chosen,
  chosenInside,
  briefed("briefed", true),
  briefed("booked-twice", false),
  model("future", [
    {
      lineId: "swap",
      commitment: "barter_goods",
      resourceType: "catalog_product",
      resourceKey: "SKU-1",
    },
  ]),
];
const product = (id: string, number: string, name: string, price: number) => ({
  id,
  product_number: number,
  name,
  price,
  currency: "EUR",
  stock: 4,
  media: [],
});
const bag = product("p-1", "SKU-1", "Everyday bag", 169);
/** A booked time is sold at the price of the product that carries the name of its pool. */
const truck = product("p-truck", "truck-pool", "Truck for a day", 89);
const records: BuyerCommerce = {
  rentals: [],
  reservations: [],
  agreements: [],
  orderNumbers: {},
  orderStateLabels: {},
  more: [],
  entitlements: [
    {
      id: "e-1",
      orderId: "o-1",
      subjectId: "orders:entitlement:member_tier",
      state: "active",
      validUntil: null,
      maxUses: 5,
      usedCount: 2,
    },
  ],
  usage: [
    {
      reference: "o-1",
      periodKey: "2026-11",
      unit: "kWh",
      consumed: 42,
      included: 10,
      totalMinor: 1280,
      currency: "EUR",
      currencyScale: 2,
    },
  ],
};

/** The shop as the server answers it; `shop` holds what a test changes. */
let shop: {
  products: ReturnType<typeof product>[];
  pools: Record<string, number>;
  space: Record<string, unknown>[];
  /** The operations the offer declares for shoppers. */
  steps: string[];
  /** The access rights of the signed-in customer, where a test needs others. */
  rights?: BuyerCommerce["entitlements"];
  execute: (body: Record<string, any>) => unknown;
};
const calls: [string, any][] = [];
const request = vi.fn(async (path: string, body?: any): Promise<any> => {
  calls.push([path, body]);
  if (path === "/store-api/commerce/models") return { models };
  if (path === "/store-api/account/commerce")
    return shop.rights ? { ...records, entitlements: shop.rights } : records;
  if (path.startsWith("/store-api/commerce/tasks/"))
    return {
      blocks: shop.steps.map((operation, slotIndex) => ({
        blockId: `b${slotIndex}`,
        taskId: "do",
        pattern: "settlement",
        operation,
        slotIndex,
      })),
    };
  if (path === "/store-api/product")
    return {
      elements: shop.products.filter(
        (p) =>
          (!body.ids && !body.search) ||
          body.ids?.includes(p.id) ||
          p.product_number.includes(body.search),
      ),
    };
  if (path === "/store-api/commerce/capacity/reserve") {
    if (!shop.pools[body.resourceKey]) throw Error("Capacity exhausted");
    const made = calls.filter(([p]) => p === path).length;
    return { id: `alloc-${made}` };
  }
  if (path === "/store-api/commerce/capacity/release")
    return { id: body.id, released: true };
  if (path.startsWith("/store-api/commerce/capacity/")) {
    const total = shop.pools[path.split("/").at(-1)!];
    return {
      pool: total ? { totalCapacity: total, unit: "unit" } : null,
      allocations: total ? [{ startsAt: 100, endsAt: 200, quantity: 1 }] : [],
    };
  }
  if (path === "/store-api/commerce/eis/action-space")
    return { actions: shop.space, blockedActions: [] };
  if (path === "/store-api/commerce/eis/execute") return shop.execute(body);
  throw Error(`Unexpected ${path}`);
});
const holds = {
  reserve: (window: object) =>
    request("/store-api/commerce/capacity/reserve", window),
  release: (id: string) =>
    request("/store-api/commerce/capacity/release", { id }),
};
const sent = (path: string) =>
  calls.filter(([p]) => p === path).map(([, body]) => body);

beforeEach(() => {
  resetFallbackQueryCache();
  calls.length = 0;
  shop = {
    products: [],
    pools: { "truck-pool": 3 },
    space: [],
    steps: [],
    execute: () => {
      throw Error("Nothing may be executed here");
    },
  };
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function hub(
  profile: string,
  operation = "",
  addToCart = vi.fn(),
  goods = false,
) {
  shop.steps = operation ? [operation] : [];
  render(
    <StorefrontContext.Provider
      value={{ shopTenant: "demo", products: [bag] } as never}
    >
      <OfferSession
        scope="demo"
        tenant="demo"
        request={request}
        buyer="customer"
        addToCart={addToCart}
        goods={goods}
        holds={holds}
      >
        <ModularStorefrontPage initialProfile={profile} locale="en-GB" />
      </OfferSession>
    </StorefrontContext.Provider>,
  );
  return addToCart;
}
/** Clicks the one step of a quote the page offers. */
const runAction = async () =>
  fireEvent.click(
    (await screen.findByRole("article")).querySelector("button")!,
  );
const quote = {
  id: "q-1",
  currency: "EUR",
  totalMinor: 16900,
};
const entry = (verb: string, more: Record<string, unknown> = {}) => ({
  actionId: `${verb}:retail`,
  verb,
  modelLockId: "retail@1.0.0",
  executable: true,
  denialReason: null,
  defaults: { modelId: "retail" },
  ...more,
});

describe("offers page", () => {
  it("never sells another article for a declared one the shop does not carry", async () => {
    const add = hub("retail", "cart.offer");
    expect(
      await screen.findByText(
        "This offer cannot be bought right now because a product is missing.",
      ),
    ).toBeInTheDocument();
    expect(screen.queryByText("Everyday bag")).toBeNull();
    expect(screen.queryByRole("button", { name: "Add to cart" })).toBeNull();
    expect(add).not.toHaveBeenCalled();
    // It looked for the article itself before giving up.
    expect(sent("/store-api/product")).toEqual([
      { ids: ["SKU-9"], limit: 100 },
      { search: "SKU-9", limit: 25 },
    ]);
  });

  it("sells the declared article even when the page shows other products first", async () => {
    shop.products = [product("p-9", "SKU-9", "Field recorder", 25)];
    const add = hub("retail");
    fireEvent.click(await screen.findByRole("button", { name: "Add to cart" }));
    await screen.findByText("Offer retail is in your cart.");
    expect(add.mock.calls).toMatchObject([[[{ referencedId: "p-9" }]]]);
  });

  it.each([
    ["starter", (line: string) => line],
    ["starter-day", inside],
  ])(
    "asks for one part of a choice, prices it alone and names what comes later: %s",
    async (sold, named) => {
      shop.products = [
        product("p-guide", "SKU-GUIDE", "Guide", 10),
        product("p-kit", "SKU-KIT", "Starter kit", 15),
        product("p-hour", "SKU-HOUR", "First lesson", 40),
      ];
      const add = hub(sold);
      const kit = await screen.findByRole("radio", {
        name: "Starter kit for €15.00",
      });
      const lesson = screen.getByRole("radio", {
        name: "First lesson for €40.00",
      });
      expect(
        [kit, lesson].some((one) => (one as HTMLInputElement).checked),
      ).toBe(false);
      expect(screen.getByText(/we add this later/)).toHaveTextContent(
        "Service",
      );
      const bundle = () =>
        screen.getByRole("region", { name: `Offer ${sold}` });
      expect(bundle()).toHaveTextContent("€10.00");
      fireEvent.click(screen.getByRole("button", { name: "Add to cart" }));
      await screen.findByText("Please choose one of the options first.");
      expect(add).not.toHaveBeenCalled();
      fireEvent.click(lesson);
      expect(bundle()).toHaveTextContent("€50.00");
      expect(
        screen.queryByText("Please choose one of the options first."),
      ).toBeNull();
      fireEvent.click(kit);
      expect(bundle()).toHaveTextContent("€25.00");
      fireEvent.click(screen.getByRole("button", { name: "Add to cart" }));
      await screen.findByText(`Offer ${sold} is in your cart.`);
      expect(
        add.mock.calls[0][0].map((item: any) => [
          item.referencedId,
          item.offer.lineId,
        ]),
      ).toEqual([
        ["p-guide", named("guide:goods")],
        ["p-kit", named("kit:goods")],
      ]);
    },
  );

  describe("for a shopper whose two addresses are taxed differently", () => {
    const priced = (...[id, sku, name, price]: Parameters<typeof product>) => ({
      ...product(id, sku, name, price * 1.2),
      withoutDelivery: { price, tax_rate: 0 },
    });
    /** Opens the offer, takes the part and reads what the whole purchase costs. */
    const total = async (sold: string, part: string, goods = false) => {
      cleanup();
      hub(sold, "", vi.fn(), goods);
      fireEvent.click(await screen.findByRole("radio", { name: part }));
      return screen.getByRole("region", { name: `Offer ${sold}` });
    };
    beforeEach(() => {
      shop.products = [
        priced("p-guide", "SKU-GUIDE", "Talk", 10),
        priced("p-kit", "SKU-KIT", "Kit", 20),
        priced("p-hour", "SKU-HOUR", "Lesson", 40),
      ];
    });

    it("names the price without a delivery where nothing of the purchase travels", async () => {
      expect(await total("visit", "Lesson for €40.00")).toHaveTextContent(
        "€50.00",
      );
      expect(await total("visit", "Kit for €24.00")).toHaveTextContent(
        "€36.00",
      );
    });

    it("prices an offer with the goods of the cart it joins, and one of several parts by itself", async () => {
      expect(await total("visit", "Lesson for €48.00", true)).toHaveTextContent(
        "€60.00",
      );
      expect(
        await total("visit-day", "Lesson for €40.00", true),
      ).toHaveTextContent("€50.00");
    });

    it("prices a download with the goods it is sold with", async () => {
      shop.products[1] = {
        ...product("p-kit", "SKU-KIT", "Kit", 20),
        extra: { digital: true },
        withDelivery: { price: 24, tax_rate: 0 },
      } as never;
      expect(await total("visit", "Kit for €20.00")).toHaveTextContent(
        "€30.00",
      );
      expect(await total("visit", "Kit for €24.00", true)).toHaveTextContent(
        "€36.00",
      );
    });
  });

  it("names the smallest price of an offer with a choice in lists", () => {
    const listed = models.find((one) => one.id === "starter")!;
    const summary = summarizeOffer(listed as never, [
      product("p-guide", "SKU-GUIDE", "Guide", 10),
      product("p-kit", "SKU-KIT", "Starter kit", 15),
      product("p-hour", "SKU-HOUR", "First lesson", 40),
    ]);
    expect([summary.total, summary.choice]).toEqual([
      { minor: 2500, unit: "EUR" },
      true,
    ]);
    expect(summary.lines.map((line) => line.id)).not.toContain("check:visit");
  });

  it("says so when the shop refuses the offer", async () => {
    shop.products = [product("p-9", "SKU-9", "Field recorder", 25)];
    hub("retail", "", vi.fn().mockRejectedValue(Error("Sold out")));
    fireEvent.click(await screen.findByRole("button", { name: "Add to cart" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "The offer was not added to the cart: Sold out",
    );
  });

  it("books only the declared pool and calls a missing one unavailable", async () => {
    shop.pools = { "other-pool": 5 };
    hub("fleet");
    await screen.findByText("Nothing can be booked here at the moment.");
    expect(screen.queryByText("Monday 09:00")).toBeNull();
    expect(sent("/store-api/commerce/capacity/reserve")).toEqual([]);
    expect(sent("/store-api/commerce/capacity/other-pool")).toEqual([]);
  });

  it("reserves the shown time and puts exactly it in the cart", async () => {
    shop.products = [truck];
    const add = hub("fleet");
    expect(await screen.findByText("2 of 3 free")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Reserve this time" }));
    await screen.findByText("Monday 09:00 is reserved for you.");
    expect(sent("/store-api/commerce/capacity/reserve")).toEqual([
      { resourceKey: "truck-pool", startsAt: 100, endsAt: 200, quantity: 1 },
    ]);
    fireEvent.click(screen.getByRole("button", { name: "Add to cart" }));
    await waitFor(() =>
      expect(add.mock.calls).toMatchObject([
        [
          [
            {
              referencedId: "p-truck",
              offer: {
                offerId: "offer:fleet",
                offerVersion: 3,
                subject: { id: "alloc:alloc-1" },
              },
            },
          ],
        ],
      ]),
    );
  });

  it("reserves one time for parts that share a booking and one each for parts that do not", async () => {
    shop.products = [
      product("p-digger", "DIG", "Digger", 150),
      product("p-briefing", "BRIEF", "Briefing", 20),
    ];
    shop.pools = { digger: 2 };
    const reserved = () => sent("/store-api/commerce/capacity/reserve");
    const windows = (add: ReturnType<typeof hub>) =>
      add.mock.calls[0][0].map((item: any) => [
        item.offer.lineId,
        item.offer.subject.id,
        item.offer.term.startEpochSecs,
      ]);
    const book = async (time: string, part: string) =>
      fireEvent.click(
        within(await screen.findByRole("region", { name: part }))
          .getByText(time)
          .closest(".vy-sf-slot-card")!
          .querySelector("button")!,
      );
    const together = hub("briefed");
    // One booking is one time, named by everything it stands for.
    await book("Monday 14:00", "Digger and Briefing");
    await screen.findByText("Monday 14:00 is reserved for you.");
    fireEvent.click(screen.getByRole("button", { name: "Add to cart" }));
    await waitFor(() => expect(together).toHaveBeenCalled());
    expect(reserved()).toHaveLength(1);
    expect(windows(together)).toEqual([
      ["machine:loan", "alloc:alloc-1", 300],
      ["briefing:hour", "alloc:alloc-1", 300],
    ]);
    cleanup();

    const apart = hub("booked-twice");
    await book("Monday 09:00", "Digger");
    await screen.findByText("Monday 09:00 is reserved for you.");
    fireEvent.click(screen.getByRole("button", { name: "Add to cart" }));
    await screen.findByText("Please choose a time first.");
    expect(apart).not.toHaveBeenCalled();
    await book("Monday 14:00", "Briefing");
    await screen.findByText("Monday 14:00 is reserved for you.");
    fireEvent.click(screen.getByRole("button", { name: "Add to cart" }));
    await waitFor(() => expect(apart).toHaveBeenCalled());
    expect(windows(apart)).toEqual([
      ["machine:loan", "alloc:alloc-2", 100],
      ["briefing:hour", "alloc:alloc-3", 300],
    ]);
  });

  it("offers no purchase while no product prices the booked time", async () => {
    hub("yard");
    expect(
      await screen.findByText(
        "This offer cannot be bought right now because a product is missing.",
      ),
    ).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Add to cart" })).toBeNull();
    expect(sent("/store-api/product")).toEqual([
      { ids: ["truck-pool"], limit: 100 },
      { search: "truck-pool", limit: 25 },
    ]);
  });

  it("drops the call for a time as soon as the time is reserved", async () => {
    shop.products = [truck];
    const add = hub("yard");
    fireEvent.click(await screen.findByRole("button", { name: "Add to cart" }));
    const missing = "Please choose a time first.";
    await screen.findByText(missing);
    expect(add).not.toHaveBeenCalled();
    fireEvent.change(screen.getByLabelText("Start"), {
      target: { value: "2027-03-01T09:00" },
    });
    fireEvent.change(screen.getByLabelText("End"), {
      target: { value: "2027-03-01T17:00" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Reserve this time" }));
    await screen.findByText(
      /^Mon,? 1 March( 2027)?, 9am to 5pm is reserved for you\.$/,
    );
    expect(screen.queryByText(missing)).toBeNull();
  });

  it("gives a time back when the shopper reserves another one", async () => {
    shop.products = [truck];
    const add = hub("yard");
    const pick = async (end: string) => {
      fireEvent.change(await screen.findByLabelText("Start"), {
        target: { value: "2027-03-01T09:00" },
      });
      fireEvent.change(screen.getByLabelText("End"), {
        target: { value: end },
      });
      fireEvent.click(
        screen.getByRole("button", { name: "Reserve this time" }),
      );
    };
    await pick("2027-03-01T17:00");
    await screen.findByText(/is reserved for you\./);
    expect(sent("/store-api/commerce/capacity/release")).toEqual([]);
    await pick("2027-03-01T12:00");
    await waitFor(() =>
      expect(sent("/store-api/commerce/capacity/reserve")).toHaveLength(2),
    );
    // The place is free again before the next one is taken, so the last place can be moved.
    expect(
      calls
        .map(([path]) => path)
        .filter((path) => /re(serve|lease)$/.test(path)),
    ).toEqual([
      "/store-api/commerce/capacity/reserve",
      "/store-api/commerce/capacity/release",
      "/store-api/commerce/capacity/reserve",
    ]);
    expect(sent("/store-api/commerce/capacity/release")).toEqual([
      { id: "alloc-1" },
    ]);
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: "Reserve this time" }),
      ).toBeEnabled(),
    );
    fireEvent.click(screen.getByRole("button", { name: "Add to cart" }));
    await waitFor(() =>
      expect(add.mock.calls).toMatchObject([
        [[{ offer: { subject: { id: "alloc:alloc-2" } } }]],
      ]),
    );
  });

  it("clears the last result while the next action still runs", async () => {
    let answer = (_: unknown) => {};
    shop.space = [entry("request_quote")];
    hub("retail", "commerce.eis.request_quote");
    await runAction();
    const refused = /did not work: Nothing may be executed here/;
    await screen.findByText(refused);
    shop.execute = () => new Promise((resolve) => (answer = resolve));
    await runAction();
    await waitFor(() =>
      expect(sent("/store-api/commerce/eis/execute")).toHaveLength(2),
    );
    expect(screen.queryByText(refused)).toBeNull();
    answer({ events: ["quote.issued"], affectedIds: ["q-1"], result: {} });
    await screen.findByText("Done: Ask for a quote.");
  });

  it("quotes a binding action first and then says that it is accepted", async () => {
    shop.space = [
      // Another offer's quote is not this offer's quote.
      entry("request_quote", {
        actionId: "request_quote:other",
        modelLockId: "other@1.0.0",
        defaults: { modelId: "other" },
      }),
      entry("request_quote"),
      entry("commit_agreement"),
    ];
    shop.execute = ({ verb }) =>
      verb === "request_quote"
        ? { events: [], affectedIds: ["q-1"], result: { quote } }
        : {
            events: ["agreement.committed"],
            affectedIds: ["agr-7"],
            result: {},
          };
    hub("retail", "commerce.eis.commit_agreement");
    await runAction();
    await screen.findByText(
      "Your price is €169.00. If you are happy with it, choose “Accept the quote”.",
    );
    await runAction();
    await screen.findByText("Thank you, the quote is accepted.");
    expect(sent("/store-api/commerce/eis/execute")).toMatchObject([
      { verb: "request_quote", args: { modelId: "retail" } },
      {
        verb: "commit_agreement",
        args: { quoteId: "q-1" },
        idempotencyKey: "accept:q-1",
      },
    ]);
  });

  it("lets the shop decide whether a quote still holds and asks for a new one once", async () => {
    shop.space = [entry("request_quote"), entry("commit_agreement")];
    let asked = 0;
    shop.execute = ({ verb }) => {
      if (verb === "request_quote")
        return {
          events: [],
          affectedIds: [],
          // By the clock of this browser every one of them ran out long ago.
          result: {
            quote: { ...quote, id: `q-${++asked}`, expiresAtEpochSecs: 1 },
          },
        };
      throw Object.assign(Error("The data has changed."), { status: 409 });
    };
    hub("retail", "commerce.eis.commit_agreement");
    await runAction();
    await screen.findByText(/Your price is €169\.00/);
    await runAction();
    await waitFor(() => expect(asked).toBe(2));
    await screen.findByText(/Your price is €169\.00/);
    await runAction();
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "“Accept the quote” did not work: The data has changed.",
    );
    expect(
      sent("/store-api/commerce/eis/execute").map(
        (call) => (call as { args: { quoteId?: string } }).args.quoteId,
      ),
    ).toEqual([undefined, "q-1", undefined, "q-2"]);
  });

  it("asks once more for the person who signed in and keeps a quote through a failure", async () => {
    shop.space = [entry("request_quote"), entry("commit_agreement")];
    let asked = 0;
    const refusals = [404, 500];
    shop.execute = ({ verb }) => {
      if (verb === "request_quote")
        return {
          events: [],
          affectedIds: [],
          result: { quote: { ...quote, id: `q-${++asked}` } },
        };
      const status = refusals.shift();
      if (status) throw Object.assign(Error("Not now"), { status });
      return {
        events: ["agreement.committed"],
        affectedIds: ["agr-7"],
        result: {},
      };
    };
    hub("retail", "commerce.eis.commit_agreement");
    await runAction();
    await screen.findByText(/Your price is €169\.00/);
    await runAction();
    await waitFor(() => expect(asked).toBe(2));
    await screen.findByText(/Your price is €169\.00/);
    await runAction();
    expect(await screen.findByRole("alert")).toHaveTextContent("Not now");
    await runAction();
    await screen.findByText("Thank you, the quote is accepted.");
    expect(
      sent("/store-api/commerce/eis/execute").map(
        (call) => (call as { args: { quoteId?: string } }).args.quoteId,
      ),
    ).toEqual([undefined, "q-1", undefined, "q-2", "q-2"]);
  });

  it("asks for a quote only where the shop makes one, and says why it failed", async () => {
    shop.products = [product("p-9", "SKU-9", "Field recorder", 25)];
    shop.space = [
      entry("request_quote", { executable: false, denialReason: "No price" }),
    ];
    hub("retail", "commerce.eis.request_quote");
    await waitFor(() =>
      expect(sent("/store-api/commerce/eis/action-space")).toHaveLength(1),
    );
    await screen.findByRole("button", { name: "Add to cart" });
    expect(screen.queryByRole("article")).toBeNull();
    cleanup();
    resetFallbackQueryCache();
    shop.space = [entry("request_quote")];
    hub("retail", "commerce.eis.request_quote");
    await runAction();
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "“Ask for a quote” did not work: Nothing may be executed here",
    );
  });

  it.each([
    "catalog.search",
    "cart.create",
    "commerce.eis.reserve_allocation",
    "orders.fulfil",
    "commerce.eis.grant_entitlement",
  ])("does not repeat or invent %s as a step of its own", async (operation) => {
    shop.products = [product("p-9", "SKU-9", "Field recorder", 25)];
    shop.space = [entry("request_quote")];
    hub("retail", operation);
    await screen.findByRole("button", { name: "Add to cart" });
    await waitFor(() =>
      expect(sent("/store-api/commerce/tasks/retail")).toHaveLength(1),
    );
    expect(screen.queryByRole("article")).toBeNull();
    expect(sent("/store-api/commerce/eis/action-space")).toEqual([]);
  });

  it("puts the time before what is included and the button that orders it", async () => {
    shop.products = [truck];
    hub("yard");
    const cart = await screen.findByRole("button", { name: "Add to cart" });
    const start = screen.getByLabelText("Start");
    const included = screen.getByRole("region", { name: "What’s included" });
    const before = (one: Element, other: Element) =>
      !!(one.compareDocumentPosition(other) & 4);
    expect(before(screen.getByText("Offer yard"), start)).toBe(true);
    expect(before(start, included)).toBe(true);
    expect(before(included.querySelector("ul")!, cart)).toBe(true);
  });

  it("says that a time is taken, and counts the own time as free", async () => {
    shop.products = [truck];
    shop.pools = { "truck-pool": 1 };
    hub("yard");
    const type = async (label: string, seconds: number) => {
      const at = new Date(seconds * 1000);
      const local = new Date(at.getTime() - at.getTimezoneOffset() * 60_000);
      fireEvent.change(await screen.findByLabelText(label), {
        target: { value: local.toISOString().slice(0, 16) },
      });
    };
    await type("Start", 60);
    await type("End", 180);
    const taken = "Nothing is free at this time. Please choose another one.";
    expect(await screen.findByText(taken)).toBeInTheDocument();
    await type("Start", 240);
    await type("End", 600);
    expect(screen.queryByText(taken)).toBeNull();
    expect(screen.getByText("Free")).toBeInTheDocument();
  });

  it("shows a visitor nothing about an account beside an offer", async () => {
    render(
      <OfferSession
        scope="guest"
        tenant="demo"
        request={request}
        buyer="guest"
        addToCart={vi.fn()}
        holds={holds}
      >
        <OfferFlow profile="energy" locale="en-GB" />
      </OfferSession>,
    );
    await screen.findByText(/cannot be bought right now/);
    expect(screen.queryByText(/Sign in/)).toBeNull();
  });
});

const place = (id: string, config: Record<string, unknown>): Block => ({
  ...newBlock("part", "en-GB", "Part"),
  id: `s-${id}`,
  part: { id, version: 1, config },
});
const sections = [
  place("offer-bundle", { modelId: "retail" }),
  place("capacity-slot", { modelId: "fleet", lineId: "truck" }),
  place("entitlement-list", {}),
  place("usage-meter", { modelId: "energy" }),
];

describe("placed offer sections", () => {
  const published = (
    blocks: Block[],
    buyer: "customer" | "guest" = "customer",
    addToCart = vi.fn(),
  ) =>
    render(
      <OfferSession
        scope={buyer}
        tenant="demo"
        request={request}
        buyer={buyer}
        addToCart={addToCart}
        holds={holds}
      >
        {blocks.map((block) => (
          <SitePart
            key={block.id}
            block={block}
            products={[bag]}
            language="en-GB"
          />
        ))}
      </OfferSession>,
    );

  it("show live prices, capacity and the customer's own records on the published page", async () => {
    shop.products = [product("p-9", "SKU-9", "Field recorder", 25)];
    published(sections);
    expect((await screen.findAllByText("€25.00")).length).toBeGreaterThan(0);
    expect(await screen.findByText("2 of 3 free")).toBeInTheDocument();
    expect(await screen.findByText("member_tier")).toBeInTheDocument();
    expect(screen.getByText("2 of 5 used")).toBeInTheDocument();
    // The latest recorded month, not a fixed one, with the rated amount.
    expect(screen.getByText(/November 2026/)).toBeInTheDocument();
    expect(screen.getByText(/42/)).toBeInTheDocument();
    expect(screen.getByText(/€12\.80/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Reserve|Select/ }));
    await screen.findByText("Monday 09:00 is reserved for you.");
  });

  it("say what an access right waits for and since when it is over", async () => {
    const right = (id: string, more: object) => ({
      ...records.entitlements[0]!,
      id,
      subjectId: id,
      ...more,
    });
    const day = 1_803_900_000;
    shop.rights = [
      right("lent", {
        state: "pending",
        waitsFor: [
          { title: "Digger", handover: true },
          { title: "Briefing", handover: false },
        ],
      }),
      right("nameless", {
        state: "pending",
        waitsFor: [{ title: null, handover: true }],
      }),
      right("taken", { state: "revoked", endedAt: day }),
      right("along", { state: "revoked", endedAt: day, endedWith: "Digger" }),
      right("soon", { validFrom: 4_000_000_000 }),
      right("open", { validFrom: 1_700_000_000 }),
    ];
    published(sections.slice(2, 3));
    const row = async (name: string) =>
      (await screen.findByText(name)).closest("li")!;
    const lent = await row("lent");
    expect(lent).toHaveTextContent("Pending");
    expect(lent).toHaveTextContent(
      /Starts when you receive Digger.*Starts after Briefing/,
    );
    expect((await row("nameless")).querySelectorAll("small")).toHaveLength(1);
    expect(await row("taken")).toHaveTextContent(
      /Ended on \d+ \w+ 2027.*Revoked/,
    );
    // What ended as the offer said it would was not taken back from anybody.
    const along = await row("along");
    expect(along).toHaveTextContent(/Ended on .* together with Digger/);
    expect(along).not.toHaveTextContent("Revoked");
    const soon = await row("soon");
    expect(soon).toHaveTextContent(/Starts on .*2096/);
    expect(soon).not.toHaveTextContent("Active");
    expect(await row("open")).not.toHaveTextContent("Starts");
  });

  it("ask guests to sign in and never request records for them", async () => {
    published(sections.slice(2), "guest");
    await screen.findByText("Sign in to see what you have access to.");
    await screen.findByText("Sign in to see your consumption.");
    expect(sent("/store-api/account/commerce")).toEqual([]);
  });

  it("name a commitment the page does not know instead of selling it as another kind", async () => {
    const add = vi.fn();
    published([place("offer-bundle", { modelId: "future" })], "customer", add);
    await screen.findByText(
      "This offer promises something this page cannot show (barter_goods), so it is not sold here.",
    );
    expect(screen.queryByText("Offer future")).toBeNull();
    expect(screen.queryByRole("button", { name: "Add to cart" })).toBeNull();
    cleanup();
    hub("future", "cart.offer", add);
    await screen.findByText(/\(barter_goods\)/);
    expect(screen.queryByRole("button", { name: "Add to cart" })).toBeNull();
    expect(add).not.toHaveBeenCalled();
  });

  it("tell the merchant in the designer which key leads nowhere", async () => {
    const page = newPage("default", "en-GB", "Offers");
    page.content.blocks = [
      place("offer-bundle", { modelId: "retail" }),
      place("offer-bundle", { modelId: "withdrawn" }),
      place("offer-bundle", { productId: "gone" }),
      place("capacity-slot", { resourceKey: "no-such-pool" }),
      place("capacity-slot", { modelId: "fleet", lineId: "boat" }),
    ].map((block, i) => ({ ...block, id: `s-${i}` }));
    render(
      <Renderer
        page={page}
        products={[bag]}
        theme={{}}
        language="en-GB"
        mainLocale="en-GB"
        request={request}
        channel="default"
        onSelect={vi.fn()}
      />,
    );
    for (const text of [
      "This offer cannot be bought right now because a product is missing. The shop has no product with the ID or number SKU-9.",
      "This offer is currently unavailable. The shop publishes no offer withdrawn.",
      "This offer is currently unavailable. The shop has no product with the ID or number gone.",
      "Nothing can be booked here at the moment. The shop has no capacity under the key no-such-pool.",
      "This offer is currently unavailable. The offer has no line boat.",
    ])
      expect(await screen.findByText(text)).toBeInTheDocument();
    expect(screen.queryByText("Everyday bag")).toBeNull();
  });

  it("say what is missing instead of vanishing or showing something else", async () => {
    published([
      // The pool next to a line that is gone does not take its place.
      place("capacity-slot", {
        modelId: "fleet",
        lineId: "boat",
        resourceKey: "truck-pool",
      }),
      place("offer-bundle", { modelId: "withdrawn" }),
      place("offer-bundle", { productId: "gone" }),
      place("capacity-slot", { resourceKey: "no-such-pool" }),
    ]);
    await waitFor(() =>
      expect(
        screen.getAllByText("This offer is currently unavailable."),
      ).toHaveLength(3),
    );
    await screen.findByText("Nothing can be booked here at the moment.");
    expect(screen.queryByText(/of 3 free/)).toBeNull();
  });

  it("show the same live offers in the designer preview without buying or reading records", async () => {
    shop.products = [product("p-9", "SKU-9", "Field recorder", 25)];
    const page = newPage("default", "en-GB", "Offers");
    page.content.blocks = sections;
    render(
      <Renderer
        page={page}
        products={[bag]}
        theme={{}}
        language="en-GB"
        mainLocale="en-GB"
        request={request}
        channel="default"
        onSelect={vi.fn()}
      />,
    );
    expect((await screen.findAllByText("€25.00")).length).toBeGreaterThan(0);
    await screen.findByText("2 of 3 free");
    await screen.findByText(
      "Signed-in customers see here what they have access to.",
    );
    await screen.findByText(
      "Signed-in customers see their own consumption here.",
    );
    expect(screen.getByText(/10 kWh/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Add to cart" })).toBeNull();
    expect(screen.queryByRole("button", { name: /Reserve/ })).toBeNull();
    expect(sent("/store-api/account/commerce")).toEqual([]);
    expect(sent("/store-api/commerce/capacity/reserve")).toEqual([]);
  });
});

const open = {
  price: { currency: "EUR" },
  checkout: { country: "DE" },
  lineItems: [] as object[],
};
it("shows a guest the rights bought with the open cart, proven by its token", async () => {
  const asked = vi.fn(async (path: string, init?: RequestInit) => {
    const proof = new Headers(init?.headers).get("sw-context-token");
    if (path === "/store-api/commerce/models") return Response.json({ models });
    if (path === "/store-api/commerce/entitlements/cart-1")
      return proof === "cart-proof"
        ? Response.json({
            entitlements: [
              {
                id: "ent-1",
                subjectId: "course-pass",
                state: "active",
                usedCount: 0,
              },
              {
                id: "ent-2",
                subjectId: "orders:entitlement:ent-course-room-access",
                title: "Course room – Lessons",
                state: "active",
                usedCount: 0,
              },
            ],
          })
        : Response.json({ errors: [{ detail: "Not found" }] }, { status: 404 });
    return Response.json({ entitlements: [] });
  });
  vi.stubGlobal("fetch", asked);
  const page = (id: string) => (
    <StorefrontContext.Provider
      value={
        {
          shopTenant: "demo",
          salesChannel: "default",
          products: [],
          openBag: vi.fn(),
          separate: { add: (first: () => Promise<unknown>) => first() },
          save: vi.fn(),
          cart: { ...open, id, token: "cart-proof" },
        } as never
      }
    >
      <StorefrontOffers>
        <EntitlementPanel locale="en-GB" />
      </StorefrontOffers>
    </StorefrontContext.Provider>
  );
  const view = render(page("cart-1"));
  expect(await screen.findByText(/course-pass/)).toBeInTheDocument();
  // A right goes by the order line that grants it.
  expect(screen.getByText("Course room – Lessons")).toBeInTheDocument();
  view.rerender(page("cart-2"));
  await waitFor(() => expect(screen.queryByText(/course-pass/)).toBeNull());
  // A guest never asks for an account's records.
  expect(asked.mock.calls.map(([path]) => path)).not.toContain(
    "/store-api/account/commerce",
  );
});

it.each([
  ["This information cannot be loaded right now.", 503],
  ["Loading", undefined],
])(
  "never asks a guest to sign in for rights the open cart may hold: %s",
  async (text, status) => {
    vi.stubGlobal("fetch", (path: string) =>
      !path.includes("/commerce/entitlements/")
        ? Promise.resolve(Response.json({ models }))
        : status
          ? Promise.resolve(
              Response.json({ errors: [{ detail: "Busy" }] }, { status }),
            )
          : new Promise(() => {}),
    );
    render(
      <StorefrontContext.Provider
        value={
          {
            shopTenant: "demo",
            salesChannel: "default",
            products: [],
            separate: { add: (first: () => Promise<unknown>) => first() },
            cart: {
              ...open,
              id: "cart-1",
              token: "cart-proof",
              price: { currency: "EUR" },
            },
          } as never
        }
      >
        <StorefrontOffers>
          <EntitlementPanel locale="en-GB" />
        </StorefrontOffers>
      </StorefrontContext.Provider>,
    );
    expect(
      await screen.findByText((shown) => shown.startsWith(text)),
    ).toBeInTheDocument();
    expect(screen.queryByText(/Sign in to see/)).toBeNull();
  },
);

it("reads the prices again once the invoice goes to another country", async () => {
  shop.products = [product("p-9", "SKU-9", "Field recorder", 25)];
  const page = (billing: string, revision: number) => (
    <StorefrontContext.Provider
      value={
        {
          shopTenant: "demo",
          salesChannel: "default",
          products: [],
          separate: { add: vi.fn() },
          cart: {
            ...open,
            id: "cart-1",
            token: "cart-proof",
            revision,
            checkout: {
              country: "AT",
              address: { country: "AT" },
              billingAddress: { country: billing },
            },
          },
        } as never
      }
    >
      <AppSurfaceProvider request={request} scopeKey="demo" public>
        <StorefrontOffers>
          <ModularStorefrontPage initialProfile="retail" locale="en-GB" />
        </StorefrontOffers>
      </AppSurfaceProvider>
    </StorefrontContext.Provider>
  );
  const reads = () => sent("/store-api/product").length;
  const view = render(page("AT", 1));
  await screen.findByRole("button", { name: "Add to cart" });
  const before = reads();
  view.rerender(page("AT", 2));
  await act(async () => {});
  expect(reads()).toBe(before);
  view.rerender(page("DE", 3));
  await waitFor(() => expect(reads()).toBeGreaterThan(before));
});
