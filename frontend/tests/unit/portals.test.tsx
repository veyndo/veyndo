/** Account, company, partner, counter and staff show the published business through the shared offers and records: each what its reader has a use and a right for, in the page document of the shop. */
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import axe from "axe-core";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cart as shopCart } from "./fixtures";
import AccountCommerce from "../../../components/customers/ui/storefront/account/AccountCommerce";
import CompanyPortal from "../../../components/customers/ui/storefront/account/CompanyPortal";
import PartnerPortal from "../../../components/customers/ui/storefront/account/PartnerPortal";
import { partnerCompanies } from "../../../components/customers/ui/storefront/account/useCompanies";
import StaffTasks from "../../../components/orders/ui/admin/modular/StaffTasks";
import RegisterOffers, {
  CounterOffers,
} from "../../../components/pos/ui/admin/pos/RegisterOffers";
import SurfaceLayout from "../../../extensions/apps/site-builder/storefront/SurfaceLayout";
import { commerceDraft } from "../../../extensions/apps/site-builder/studio/commerce-layout-draft";
import {
  commerceLayouts,
  layoutKind,
} from "../../../extensions/apps/site-builder/commerce-layout";
import { newBlock } from "../../../extensions/apps/site-builder/model";
import { QueryProvider } from "../../src/kit/query";
import { resetFallbackQueryCache } from "../../src/kit/query/hooks";
import type { CompanyContext } from "../../src/shared/b2b/types";
import { withQuantity } from "../../src/shared/commerce/cart-offers";
import type { ModelSummary } from "../../src/shared/commerce/offer-model";
import {
  OfferSession,
  type BuyerCommerce,
} from "../../src/shared/commerce/offer-session";
import { recordRows } from "../../src/shared/commerce/RecordPanel";
import {
  promises,
  publishedOffers,
  recordParts,
  SURFACES,
  surfaceOffers,
  usesSurface,
} from "../../src/shared/commerce/surfaces";
import { LocaleProvider } from "../../src/shared/i18n/i18n";

const api = vi.hoisted(() => vi.fn());
vi.mock("../../src/shared/api/shop-api", async (original) => ({
  ...(await original<object>()),
  shopApi: api,
}));

const line = (commitment: string, resourceKey: string, resourceType = "") => ({
  lineId: commitment,
  commitment,
  charge: "once",
  resourceType:
    resourceType ||
    (commitment === "reserve_window" || commitment === "loan_and_return"
      ? "capacity_window"
      : commitment === "grant_access"
        ? "entitlement"
        : "catalog_product"),
  resourceKey,
});
const model = (
  id: string,
  title: string,
  lines: ReturnType<typeof line>[],
  published = true,
): ModelSummary => ({
  id,
  version: "1.0.0",
  title,
  source: published ? "custom" : "builtin",
  published,
  offer: { id: `offer:${id}`, version: 2 },
  offerPlan: {
    profileId: id,
    profileVersion: "1.0.0",
    authority: "declared_model",
    requiresCatalogProduct: false,
    lines,
  } as ModelSummary["offerPlan"],
});
const rental = model("lift", "Lift by the day", [
  line("reserve_window", "lift"),
  line("loan_and_return", "lift"),
]);
const pass = model("pass", "Workshop pass", [line("grant_access", "pass")]);
const shared = {
  ...model("market", "Bag by a partner", [
    line("deliver", "BAG"),
    line("split_settlement", "firm-1", "split"),
  ]),
  description: "Sewn by a partner of the shop",
};
const foreign = model("other-market", "Bag by somebody else", [
  line("deliver", "BAG"),
  line("split_settlement", "firm-2", "split"),
]);
const unused = model("usage", "Energy", [line("meter_usage", "kwh")], false);

const products = ["lift", "pass", "BAG", "firm-1", "firm-2"].map((key) => ({
  id: `p-${key}`,
  product_number: key,
  name: `Product ${key}`,
  price: 40,
  currency: "EUR",
  stock: 5,
  media: [],
}));
const sold = { id: "lift", version: "1.0.0" };
const records: BuyerCommerce = {
  entitlements: [],
  usage: [],
  rentals: [
    {
      id: "r-1",
      orderId: "o-1",
      resourceKey: "lift",
      state: "handed_over",
      startsAt: 100,
      dueAt: 200,
      depositMinor: 25_000,
      depositCapturedMinor: 0,
      currency: "EUR",
      currencyScale: 2,
      model: sold,
    },
  ],
  reservations: [],
  agreements: [
    {
      id: "a-1",
      orderId: "o-1",
      status: "open",
      openObligations: 2,
      createdAt: 50,
      model: sold,
    },
  ],
  orderNumbers: { "o-1": "10001" },
  orderStateLabels: { open: { en: "New", de: "Neu" } },
  more: [],
};
const share = {
  orderNumber: "10001",
  orderedAt: 50,
  orderState: "open",
  role: "executor",
  shareMinor: 7000,
  refundedMinor: 0,
  released: false,
  state: "open" as const,
  currency: "EUR",
  currencyScale: 2,
  model: { id: "market", version: "1.0.0" },
};

let models: ModelSummary[];
let answers: BuyerCommerce;
const calls: [string, any][] = [];
let offline = false;
const request = vi.fn(
  async (
    path: string,
    body?: any,
    _method?: string,
    _options?: { salesChannel?: string },
  ): Promise<any> => {
    calls.push([path, body]);
    if (offline) throw Error("offline");
    if (path === "/store-api/commerce/models") return { models };
    if (path.startsWith("/store-api/account/commerce")) return answers;
    if (path.startsWith("/store-api/commerce/tasks/")) return { blocks: [] };
    if (path === "/store-api/product") return { elements: products };
    if (path === "/store-api/apps/surfaces") return { publicApps: [] };
    if (path.endsWith("/capacity/reserve")) return { id: "hold-1" };
    if (path.startsWith("/store-api/commerce/capacity/"))
      return { pool: { totalCapacity: 3, unit: "unit" }, allocations: [] };
    throw Error(`Unexpected ${path}`);
  },
);
const sent = (path: string) =>
  calls.filter(([p]) => p === path).map(([, body]) => body);

beforeEach(() => {
  resetFallbackQueryCache();
  calls.length = 0;
  request.mockClear();
  offline = false;
  models = [rental, pass, shared, foreign, unused];
  answers = structuredClone(records);
});
afterEach(cleanup);

/** The accessibility rules of a section; the page around it brings the landmarks. */
const problems = async () =>
  (await axe.run(document.body, { rules: { region: { enabled: false } } }))
    .violations;
const customer = (
  children: ReactNode,
  addToCart = vi.fn(async (_items: unknown[]) => {}),
) =>
  render(
    <LocaleProvider>
      <QueryProvider scope={`${Math.random()}`}>
        <OfferSession
          scope="unit"
          tenant="unit"
          request={request}
          buyer="customer"
          addToCart={addToCart}
          holds={{
            reserve: (window) => request("/capacity/reserve", window),
            release: async () => {},
          }}
        >
          {children}
        </OfferSession>
      </QueryProvider>
    </LocaleProvider>,
  );
const context = (
  permissions: string[],
  companyId = "firm-1",
  id = "unit-1",
): CompanyContext =>
  ({
    id,
    companyId,
    company: { name: { "en-GB": "ACME" } },
    data: {
      name: { "en-GB": "Purchasing" },
      active: true,
      currency: "EUR",
      requireOrderReference: false,
      prices: [],
      terms: {},
    },
    member: { active: true, permissions },
  }) as unknown as CompanyContext;

describe("which surface a business uses", () => {
  it("shows a surface only for promises it has something to show for", () => {
    const of = (commitments: string[]) =>
      SURFACES.filter((surface) => usesSurface(surface, commitments));
    expect(of([])).toEqual([]);
    expect(of(["deliver"])).toEqual(["account", "company", "counter"]);
    expect(of(["loan_and_return"])).toEqual([
      "account",
      "company",
      "booking",
      "counter",
      "staff",
    ]);
    expect(of(["split_settlement"])).toEqual([
      "account",
      "company",
      "partner",
      "marketplace",
      "counter",
    ]);
  });

  it("leaves out built-in models the shop did not switch on and offers nobody can sell", () => {
    expect([...promises(models)]).not.toContain("meter_usage");
    expect(surfaceOffers("counter", [unused])).toEqual([]);
    // The server says that nobody can buy it: no page offers it, and the portals keep the sections of the business.
    const unpriced = { ...rental, buyable: false };
    for (const surface of SURFACES)
      expect(surfaceOffers(surface, [unpriced])).toEqual([]);
    expect(publishedOffers([unpriced, { ...pass, buyable: true }])).toEqual([
      { ...pass, buyable: true },
    ]);
    expect([...promises([unpriced])]).toEqual([
      "reserve_window",
      "loan_and_return",
    ]);
    const strange = model("swap", "Swap", [line("barter_goods", "BAG")]);
    expect(surfaceOffers("counter", [strange, pass])).toEqual([pass]);
    expect(surfaceOffers("booking", models)).toEqual([rental]);
    expect(surfaceOffers("marketplace", models)).toEqual([shared, foreign]);
  });

  it("starts a portal with the records its promises leave behind, each kind once", () => {
    const kinds = recordParts(["loan_and_return", "deliver", "grant_access"]);
    expect(
      kinds.map((part) =>
        part.id === "record-list" ? part.config.recordKind : part.id,
      ),
    ).toEqual(["rentals", "entitlement-list", "agreements"]);
    expect(recordParts([])).toEqual([]);
  });
});

describe("records", () => {
  it("names an overdue return, its deposit and the offer without its version", () => {
    const [row] = recordRows("rentals", records, models, "en-GB", 300);
    expect(row).toMatchObject({
      late: true,
      endsAt: 200,
      orderNumber: "10001",
      model: "Lift by the day",
      amounts: [{ kind: "deposit", amount: 250, currency: "EUR" }],
    });
    expect(row!.startsAt).toBeUndefined();
    // The shop says what time it is; a sandbox can live in another year than this browser.
    for (const [now, late] of [
      [150, false],
      [300, true],
    ] as const)
      expect(
        recordRows("rentals", { ...records, now }, models, "en-GB")[0]!.late,
      ).toBe(late);
  });

  it("keeps the name a record was sold under, also when the offer is called something else today", () => {
    const [row] = recordRows(
      "rentals",
      {
        ...records,
        rentals: [
          {
            ...records.rentals[0]!,
            model: { ...sold, title: "Lift for a weekend" },
          },
        ],
      },
      models,
      "en-GB",
    );
    expect(row!.model).toBe("Lift for a weekend");
  });

  it("calls a rented thing and a booked time what the shop calls them, and an older answer by its pool", () => {
    const booking = {
      id: "b-1",
      orderId: "o-1",
      resourceKey: "bay-1",
      startsAt: 100,
      endsAt: 200,
      quantity: 1,
      state: "committed",
      model: sold,
    };
    const named = {
      ...records,
      rentals: [{ ...records.rentals[0]!, title: "Hebebühne" }],
      reservations: [{ ...booking, title: "Montageplatz" }, booking],
    };
    const titles = (kind: "rentals" | "bookings") =>
      recordRows(kind, named, models, "de-DE").map((row) => row.title);
    expect(titles("rentals")).toEqual(["Hebebühne"]);
    expect(titles("bookings")).toEqual(["Montageplatz", "bay-1"]);
  });

  it("states a share with what refunds took back", () => {
    const rows = recordRows(
      "payouts",
      {
        ...records,
        shares: [
          share,
          { ...share, state: "refunded", refundedMinor: 7000 },
          {
            ...share,
            state: "released",
            released: true,
            refundedMinor: 1000,
          },
          {
            ...share,
            state: "to_recover",
            released: true,
            refundedMinor: 7000,
            owedBackMinor: 6000,
            repaidMinor: 1000,
            setOffMinor: 500,
          },
          // The share the shop keeps is no payout.
          { ...share, state: "own", role: "platform" },
        ],
      },
      models,
      "de-DE",
    );
    expect(rows.map((row) => row.state)).toEqual([
      "open",
      "refunded",
      "released",
      "to_recover",
    ]);
    expect(rows[3]!.amounts).toContainEqual({
      kind: "owed_back",
      currency: "EUR",
      amount: 60,
    });
    expect(rows[3]!.amounts).toMatchObject([
      { kind: "share", amount: 70 },
      { kind: "refunded", amount: 70 },
      { kind: "owed_back", amount: 60 },
      { kind: "paid_back", amount: 10 },
      { kind: "set_off", amount: 5 },
    ]);
    // A partner reads its money, not how the shop files the order.
    expect(rows[0]!.orderState).toBeUndefined();
    // The share of a bill of metered use names the time it is for.
    const [use] = recordRows(
      "payouts",
      { ...records, shares: [{ ...share, periodKey: "2027-03" }] },
      models,
      "de-DE",
    );
    expect(use!.title).toBe(`${rows[0]!.title}, März 2027`);
    expect(rows[2]!.amounts).toMatchObject([
      { kind: "share", amount: 70 },
      { kind: "refunded", amount: 10 },
    ]);
  });
});

describe("page documents", () => {
  it.each(commerceLayouts)("draws %s from its document", (kind) => {
    const page = commerceDraft(kind, "default", "en-GB", "de-DE", [
      { id: "record-list", config: { recordKind: "rentals" } },
    ]);
    expect(layoutKind(page)).toBe(kind);
    expect(page.title["de-DE"]).not.toBe(page.title["en-GB"]);
  });

  it("keeps the order and the texts the shop gave a surface", async () => {
    const page = commerceDraft("account", "default", "en-GB", "en-GB", [
      { id: "record-list", config: { recordKind: "rentals" } },
    ]);
    const note = newBlock("text", "en-GB", "Bring your ID");
    page.content.blocks = [note, ...[...page.content.blocks].reverse()];
    customer(
      <SurfaceLayout
        kind="account"
        language="en-GB"
        sections={{ overview: <p>Orders of the shop</p> }}
        parts={[{ id: "entitlement-list", config: {} }]}
        host={{
          pages: [page],
          channel: "default",
          products: [],
          request,
          mainLocale: "en-GB",
        }}
      />,
    );
    const rentals = await screen.findByText("Overdue");
    const text = document.body.textContent!;
    expect(text.indexOf("Bring your ID")).toBeLessThan(text.indexOf("Overdue"));
    expect(
      rentals.compareDocumentPosition(screen.getByText("Orders of the shop")),
    ).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
    // The document decides; the starting sections are not added to it.
    expect(screen.queryByText("Your access")).toBeNull();
  });
});

describe("customer account", () => {
  const account = (onOrder = vi.fn()) => {
    customer(
      <AccountCommerce
        overview={<p>Orders of the shop</p>}
        onOrder={onOrder}
        onAdded={() => {}}
      />,
    );
    return onOrder;
  };
  it("shows a landlord's customer the rental, its return and deposit and opens the order", async () => {
    const open = account();
    const rentals = await screen.findByRole("region", {
      name: "Rentals and returns",
    });
    expect(rentals).toHaveTextContent("Overdue");
    expect(rentals).toHaveTextContent("€250.00");
    fireEvent.click(within(rentals).getByRole("button", { name: /10001/ }));
    expect(open).toHaveBeenCalledWith("o-1");
    expect(await problems()).toEqual([]);
  });

  it("adds no section to a shop that only sells goods", async () => {
    models = [unused];
    answers = { ...records, rentals: [], agreements: [], orderNumbers: {} };
    account();
    await waitFor(() =>
      expect(sent("/store-api/account/commerce")).toHaveLength(1),
    );
    expect(screen.getByText("Orders of the shop")).toBeInTheDocument();
    expect(screen.queryAllByRole("region")).toEqual([]);
  });

  it("keeps the records of an offer the shop no longer sells", async () => {
    models = [];
    account();
    expect(
      await screen.findByRole("region", {
        name: "Rentals and returns",
      }),
    ).toBeInTheDocument();
  });
});

describe("company portal", () => {
  const portal = (permissions: string[], bound: boolean, onAdded = vi.fn()) => {
    api.mockImplementation(async (path: string) =>
      path.endsWith("/contexts")
        ? {
            mainLocale: "en-GB",
            locales: ["en-GB"],
            elements: [context(permissions)],
          }
        : { elements: [] },
    );
    const add = vi.fn(async (_items: unknown[]) => {});
    customer(
      <CompanyPortal
        cart={
          {
            ...shopCart,
            b2b: bound ? { unitId: "unit-1", role: "buyer" } : undefined,
          } as never
        }
        onCart={() => {}}
        customerId="buyer"
        busy={false}
        run={(task) => task()}
        onAdded={onAdded}
      />,
      add,
    );
    return { add, onAdded };
  };

  it("sells the offers for the unit of the cart and shows the company's records", async () => {
    const { add, onAdded } = portal(["buy", "companyOrders"], true);
    const offers = await screen.findByRole("region", {
      name: "Offers for your company",
    });
    fireEvent.click(
      within(offers).getByRole("button", { name: "Workshop pass" }),
    );
    fireEvent.click(
      await within(offers).findByRole("button", { name: "Add to cart" }),
    );
    await waitFor(() => expect(onAdded).toHaveBeenCalled());
    expect(add.mock.calls).toMatchObject([
      [[{ offer: { offerId: "offer:pass", offerVersion: 2 } }]],
    ]);
    expect(
      await screen.findByRole("region", {
        name: "Rentals and returns",
      }),
    ).toBeInTheDocument();
    expect(calls.map(([path]) => path)).toContain(
      "/store-api/account/commerce?company=firm-1",
    );
  });

  it("asks for the unit first, and offers nothing to an employee who may not buy", async () => {
    portal(["buy"], false);
    expect(
      await screen.findByText(/Choose the purchasing unit you buy for/),
    ).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Workshop pass" })).toBeNull();
    cleanup();
    resetFallbackQueryCache();
    portal(["approve"], true);
    await screen.findByRole("region", {
      name: "Rentals and returns",
    });
    expect(screen.queryByText("Offers for your company")).toBeNull();
  });
});

describe("partner portal", () => {
  it("shows the partner its own offers, orders and payouts, and sells nothing", async () => {
    answers = { ...records, shares: [share] };
    customer(
      <PartnerPortal companies={[context(["payouts"])]} mainLocale="en-GB" />,
    );
    await waitFor(() =>
      expect(screen.getByRole("region", { name: "Payouts" })).toHaveTextContent(
        "€70.00",
      ),
    );
    expect(screen.getByRole("region", { name: "Payouts" })).toHaveTextContent(
      "10001",
    );
    const offers = screen.getByRole("region", {
      name: "Offers you have a share in",
    });
    await within(offers).findAllByText(/Product BAG/);
    expect(offers).toHaveTextContent("Bag by a partner");
    // The description belongs to the card of its offer, below the name.
    expect(
      within(offers).getByRole("region", { name: "Bag by a partner" }),
    ).toHaveTextContent(/Bag by a partner.*Sewn by a partner of the shop/);
    expect(offers).not.toHaveTextContent("somebody else");
    expect(screen.queryByRole("button", { name: "Add to cart" })).toBeNull();
    expect(await problems()).toEqual([]);
  });

  it("tells the partner first when it is needed, for what and for which order", async () => {
    const startsAt = Date.UTC(2027, 7, 5, 7) / 1000;
    answers = {
      ...records,
      shares: [share],
      appointments: [
        {
          id: "w-1",
          orderNumber: "10007",
          startsAt,
          endsAt: startsAt + 3 * 3600,
          quantity: 1,
          resourceKey: "bay-1",
          work: ["Fitting the charger"],
          offer: "Charging at home",
        },
      ],
    };
    customer(
      <PartnerPortal companies={[context(["payouts"])]} mainLocale="en-GB" />,
    );
    await screen.findByText("Fitting the charger");
    const needed = screen.getByRole("region", { name: "When you are needed" });
    expect(needed).toHaveTextContent("Part of “Charging at home”");
    expect(needed).toHaveTextContent("10007");
    expect(needed).toHaveTextContent(/5 Aug(ust)? 2027/);
    // How the shop files the time is no word for the partner.
    expect(needed).not.toHaveTextContent("bay-1");
    const payouts = screen.getByRole("region", { name: "Payouts" });
    expect(
      needed.compareDocumentPosition(payouts) &
        Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
  });

  it("tells a partner with nothing planned from one who may not see it", async () => {
    answers = { ...records, shares: [], appointments: [] };
    customer(
      <PartnerPortal companies={[context(["payouts"])]} mainLocale="en-GB" />,
    );
    expect(
      await screen.findByText("Nothing is planned for you at the moment."),
    ).toBeInTheDocument();
    cleanup();
    resetFallbackQueryCache();
    answers = { ...records };
    customer(
      <PartnerPortal companies={[context(["payouts"])]} mainLocale="en-GB" />,
    );
    expect(
      await screen.findByText("Your company account has no right to see this."),
    ).toBeInTheDocument();
  });

  it("belongs to employees who may see payouts, once per company", () => {
    const elements = [
      context(["buy"], "firm-1", "a"),
      context(["payouts"], "firm-1", "b"),
      context(["payouts"], "firm-1", "c"),
      context(["buy"], "firm-3", "d"),
    ];
    expect(
      partnerCompanies({ elements, mainLocale: "", locales: [] }).map(
        (company) => company.id,
      ),
    ).toEqual(["b"]);
  });
});

describe("counter", () => {
  const counter = (
    sell = vi.fn(async (_items: unknown[]) => {}),
    command = vi.fn(async (_operation: string, _body?: unknown) => ({
      elements: products,
    })),
  ) => {
    render(
      <LocaleProvider>
        <QueryProvider scope={`${Math.random()}`}>
          <CounterOffers
            register={
              {
                cart: {
                  id: "cart-1",
                  token: "synthetic-cart",
                  price: { currency: "EUR" },
                },
                command,
                sell,
              } as never
            }
            request={request as never}
            workspace="unit"
            channel="store-1"
            locale="en-GB"
          >
            <RegisterOffers locale="en-GB" />
          </CounterOffers>
        </QueryProvider>
      </LocaleProvider>,
    );
    return { sell, command };
  };

  it("holds a time per booking for the open sale and adds the whole offer", async () => {
    models = [rental];
    const { sell, command } = counter();
    // Every booking has its own time on the page, one below the other.
    const book = async (
      index: number,
      from: string,
      to: string,
      says: RegExp,
    ) => {
      fireEvent.change((await screen.findAllByLabelText("Start"))[index]!, {
        target: { value: `2027-03-01T${from}` },
      });
      fireEvent.change(screen.getAllByLabelText("End")[index]!, {
        target: { value: `2027-03-01T${to}` },
      });
      fireEvent.click(
        screen.getAllByRole("button", { name: "Reserve this time" })[index]!,
      );
      await screen.findByText(says);
    };
    await book(0, "09:00", "17:00", /9am to 5pm is reserved for you\.$/);
    // The appointment and the loan are two bookings; one reservation does not stand for both.
    fireEvent.click(screen.getByRole("button", { name: "Add to cart" }));
    await screen.findByText("Please choose a time first.");
    expect(sell).not.toHaveBeenCalled();
    await book(1, "18:00", "19:00", /6pm to 7pm is reserved for you\.$/);
    expect(sent("/api/merchant/commerce/capacity/reserve")).toMatchObject([
      { resourceKey: "lift", quantity: 1, cartId: "cart-1" },
      { resourceKey: "lift", quantity: 1, cartId: "cart-1" },
    ]);
    fireEvent.click(screen.getByRole("button", { name: "Add to cart" }));
    await waitFor(() => expect(sell).toHaveBeenCalled());
    expect(sell.mock.calls[0]![0]).toHaveLength(2);
    // Prices come from the register's own catalogue in the currency of the sale.
    expect(command).toHaveBeenCalledWith("catalog", {
      cartToken: "synthetic-cart",
      productIds: ["lift"],
    });
  });

  it("sells an access right without showing records of a signed-in buyer", async () => {
    models = [pass];
    const { sell } = counter();
    fireEvent.click(await screen.findByRole("button", { name: "Add to cart" }));
    await waitFor(() => expect(sell).toHaveBeenCalled());
    expect(sent("/store-api/account/commerce")).toEqual([]);
    expect(screen.queryByText(/Sign in/)).toBeNull();
  });

  it("stays away from a register without published offers", async () => {
    models = [unused];
    counter();
    await waitFor(() =>
      expect(sent("/store-api/commerce/models")).toHaveLength(1),
    );
    expect(screen.queryByRole("region")).toBeNull();
  });

  it("asks the shop's own routes outside the register's channel, which serves only cashiers", async () => {
    models = [rental];
    counter();
    await screen.findAllByLabelText("Start");
    const shopper = request.mock.calls.filter(([path]) =>
      String(path).startsWith("/store-api/"),
    );
    expect(shopper.length).toBeGreaterThan(0);
    for (const [, , , options] of shopper)
      expect(options?.salesChannel).toBeUndefined();
  });

  it("says that the offers could not be read", async () => {
    offline = true;
    counter();
    expect(
      await screen.findByText("This information cannot be loaded right now."),
    ).toBeVisible();
  });

  it("changes and removes the lines of an offer together", () => {
    const lines = [
      { id: "a", quantity: 1, offer: { offerId: "offer:lift" } },
      { id: "b", quantity: 1, offer: { offerId: "offer:lift" } },
      { id: "c", quantity: 1, offer: { offerId: "offer:pass" } },
      { id: "d", quantity: 4 },
    ];
    const quantities = (index: number, quantity: number) =>
      withQuantity(lines, lines[index]!, quantity).map(
        (l) => `${l.id}${l.quantity}`,
      );
    expect(quantities(0, 3)).toEqual(["a3", "b3", "c1", "d4"]);
    expect(quantities(1, 0)).toEqual(["c1", "d4"]);
    expect(quantities(3, 0)).toEqual(["a1", "b1", "c1"]);
  });
});

describe("staff tasks", () => {
  const show = (lines: ReturnType<typeof line>[]) => {
    const read = vi.fn(async (path: string, body?: any) => {
      calls.push([path, body]);
      if (path === "/api/merchant/commerce/models/active")
        return { models: [{ id: "m", offerPlan: { lines } }] };
      if (path === "/store-api/apps/surfaces") return { publicApps: [] };
      return {
        total: 0,
        elements: [],
        nextCursor: null,
        orderNumbers: {},
        create: [],
        withheld: [],
      };
    });
    render(
      <LocaleProvider>
        <QueryProvider scope={`${Math.random()}`}>
          <StaffTasks
            request={read as never}
            workspace="unit"
            onOrder={() => {}}
          />
        </QueryProvider>
      </LocaleProvider>,
    );
  };
  const headings = () =>
    screen
      .queryAllByRole("heading", { level: 2 })
      .map((heading) => heading.textContent);

  it("lists what is to be handed over and taken back for a rental shop", async () => {
    show([line("loan_and_return", "lift")]);
    await waitFor(() =>
      expect(headings()).toEqual(["To hand over", "To take back"]),
    );
    const asked = calls
      .map(([path]) => path)
      .filter((path) => path.includes("/records/rentals"));
    expect(asked.some((path) => path.includes("reserved"))).toBe(true);
    expect(asked.some((path) => path.includes("handed_over"))).toBe(true);
  });

  it("says that a shop which only delivers has no such task", async () => {
    show([line("deliver", "BAG")]);
    expect(
      await screen.findByText(/nothing to hand over, nobody to let in/),
    ).toBeInTheDocument();
    expect(headings()).toEqual([]);
  });
});

it.each([
  ["en-GB", "Rentals and returns", "Overdue"],
  ["de-DE", "Mieten und Rückgaben", "Überfällig"],
  ["fr-FR", "Locations et retours", "En retard"],
  ["es-ES", "Alquileres y devoluciones", "Con retraso"],
])("names the records in %s", async (locale, heading, late) => {
  const { storefrontText, recordKindText } =
    await import("../../src/kit/storefront");
  const t = storefrontText(locale);
  expect(recordKindText(t, "rentals")).toBe(heading);
  expect(t("recordLate")).toBe(late);
});
