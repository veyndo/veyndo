/** Live offers of one shop: models, products, capacity and the signed-in buyer's own records, shared by the business-model page, site sections and the designer preview. */
import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { withQuery } from "../../kit/api";
import { useQuery, useQueryCache } from "../../kit/query";
import { listedName } from "../i18n/business-model-names";
import type { RequestFn } from "../api/types";
import { freeUnits, type Allocation, type Period } from "./capacity";
import {
  bookedTimes,
  buildOfferCartItems,
  isIn,
  laterLines,
  offerChoices,
  offerLines,
  pricedBy,
  pricedFor,
  pricedInOffer,
  purchaseTravels,
  productIsChoice,
  statedMetering,
  readSlots,
  resolveLineProduct,
  sellableLines,
  takenLines,
  type Booking,
  type CatalogProductOption,
  type CommitmentSpec,
  type DeclaredSlot,
  type ModelSummary,
  type OfferBuildResult,
  type OfferCartItemPayload,
} from "./offer-model";

const NONE: ReadonlySet<string> = new Set();

export type OfferProduct = CatalogProductOption & { currency?: string };

/** A chosen window; it carries an allocation once the shop reserved it. */
export type ChosenWindow = { slot: DeclaredSlot; id?: string };

/** One access right as `/store-api/account/commerce` shows it to its owner. */
export type BuyerEntitlement = {
  id: string;
  orderId: string;
  subjectId: string;
  /** What the buyer read on the order line that grants the right. */
  title?: string;
  state: "pending" | "active" | "suspended" | "revoked" | "expired";
  /** While it is pending: the parts of the offer whose handover or end comes first. */
  waitsFor?: { title?: string; handover: boolean }[];
  /** Once it is over: since when, and the part it ended with. */
  endedAt?: number;
  endedWith?: string;
  validFrom?: number | null;
  validUntil: number | null;
  maxUses: number | null;
  usedCount: number;
};
/** The consumption of one order or subscription in one period; the charge exists once the period is rated. */
export type BuyerUsage = {
  reference: string;
  periodKey: string;
  unit: string | null;
  consumed: number;
  included: number | null;
  totalMinor: number | null;
  currency: string | null;
  currencyScale: number | null;
};
/** The published version a record was made with, under the name its offer had when it was sold. */
export type RecordModel = {
  id: string;
  version: string;
  title?: string;
} | null;
export type BuyerRental = {
  id: string;
  orderId: string;
  resourceKey: string;
  /** What is rented as the shop calls it; an older server names the pool only. */
  title?: string;
  state: string;
  startsAt: number | null;
  dueAt: number | null;
  depositMinor: number;
  depositCapturedMinor: number;
  currency: string | null;
  currencyScale: number | null;
  model: RecordModel;
};
export type BuyerBooking = {
  id: string;
  orderId: string;
  resourceKey: string;
  /** What is booked as the shop calls it; an older server names the pool only. */
  title?: string;
  startsAt: number;
  endsAt: number;
  quantity: number;
  state: string;
  model: RecordModel;
};
export type BuyerAgreement = {
  id: string;
  orderId: string;
  status: string;
  openObligations: number;
  createdAt: number;
  model: RecordModel;
};
/** What the shop owes or paid the reader's company as a partner; shares of others are never part of the answer. */
export type PartnerShare = {
  orderNumber: string;
  orderedAt: number;
  /** The billed period of use the share is of; none for a share of the price. */
  periodKey?: string;
  orderState: string | null;
  role: string;
  shareMinor: number;
  refundedMinor: number;
  released: boolean;
  /** `own` stays with the shop; `to_recover` was paid out before a refund took from it. */
  state: "own" | "open" | "released" | "refunded" | "to_recover";
  /** What the partner owes back after a refund that came later than the payout. */
  owedBackMinor?: number;
  /** What the partner paid back or was deducted from another payout for this share. */
  repaidMinor?: number;
  /** What this payout was less because the partner owed it from other orders. */
  setOffMinor?: number;
  currency: string;
  currencyScale: number;
  model: RecordModel;
};
/** A time the reader's company is needed at as a partner of the shop. */
export type PartnerAppointment = {
  id: string;
  orderNumber: string;
  startsAt: number;
  endsAt: number;
  quantity: number;
  resourceKey: string;
  /** What the partner does then, in the words of the offer. */
  work: string[];
  offer?: string;
};

export type BuyerCommerce = {
  entitlements: BuyerEntitlement[];
  usage: BuyerUsage[];
  rentals: BuyerRental[];
  reservations: BuyerBooking[];
  agreements: BuyerAgreement[];
  /** Only for an employee who may see what the shop pays the company. */
  shares?: PartnerShare[];
  /** There where the shares are; an older server does not name them. */
  appointments?: PartnerAppointment[];
  /** The time of the shop in seconds; a guest's rights come without it. */
  now?: number;
  /** The number of each order the records name. */
  orderNumbers: Record<string, string | null>;
  /** What the shop calls the states of an order, by state and language. */
  orderStateLabels: Record<string, Record<string, string>>;
  /** The kinds that have older records than these. */
  more: string[];
};
const records = (answer: Partial<BuyerCommerce> | null): BuyerCommerce => ({
  entitlements: answer?.entitlements ?? [],
  usage: answer?.usage ?? [],
  rentals: answer?.rentals ?? [],
  reservations: answer?.reservations ?? [],
  agreements: answer?.agreements ?? [],
  shares: answer?.shares,
  appointments: answer?.appointments,
  now: answer?.now,
  orderNumbers: answer?.orderNumbers ?? {},
  orderStateLabels: answer?.orderStateLabels ?? {},
  more: answer?.more ?? [],
});

export type CapacityHolds = {
  reserve: (window: {
    resourceKey: string;
    startsAt: number;
    endsAt: number;
    quantity: number;
  }) => Promise<{ id: string }>;
  release: (id: string) => Promise<unknown>;
};

type OfferShop = {
  /** Separates cached answers of shops, channels, currencies and customers. */
  scope: string;
  tenant: string;
  /** The language of the reader; a built-in model without a name of the shop's own is called by it. */
  locale?: string;
  request: RequestFn;
  /** `preview` only reads: a designer neither reserves nor buys, and has no records of its own. `counter` sells to somebody else, so it has none either. */
  buyer: "customer" | "guest" | "counter" | "preview";
  addToCart?: (items: OfferCartItemPayload[]) => Promise<void>;
  /** Whether something in the open cart travels: an offer that joins it is priced with it. */
  goods?: boolean;
  /** Holds times for the shopper's cart, which opens with the first one; a preview has no cart. */
  holds?: CapacityHolds;
  /** Reads what a guest bought with the open cart; the caller proves the cart with its token. */
  guestRights?: { cart: string; read: () => Promise<BuyerEntitlement[]> };
  /** Where the shopper signs in for steps a page on another origin cannot do; the storefront itself does them. */
  accountHref?: (profile: string) => string;
  /** The company whose records the sections show; without one they show the person's own. */
  company?: string;
  /** Opens an order of the reader where the page can show one. */
  openOrder?: (id: string) => void;
  /** The chosen times by the name of the booked time, see `bookedTimes`. */
  windows: ReadonlyMap<string, ChosenWindow>;
  chooseWindow: (time: string, window: ChosenWindow | undefined) => void;
  /** Reservations no cart line stands for yet, by booked time. */
  reserved: Map<string, Booking>;
  /** The parts taken where an offer leaves a choice, by offer. */
  taken: ReadonlyMap<string, ReadonlySet<string>>;
  /** Takes one part of a group in place of the one taken before. */
  takePart: (model: string, group: readonly string[], part: string) => void;
};
const Shop = createContext<OfferShop | null>(null);

/** Whether a surrounding page already provides live offers. */
export const useHasOfferSession = () => useContext(Shop) !== null;

/** Everything below shares one set of loaded offers and reserved windows. */
export function OfferSession({
  scope,
  tenant,
  request,
  buyer,
  addToCart,
  goods,
  holds,
  guestRights,
  accountHref,
  children,
}: Omit<
  OfferShop,
  "windows" | "chooseWindow" | "reserved" | "taken" | "takePart"
> & {
  children: ReactNode;
}) {
  const reserved = useRef(new Map<string, Booking>()).current;
  const [chosen, setChosen] = useState<
    ReadonlyMap<string, ReadonlyMap<string, ChosenWindow>>
  >(new Map());
  const chooseWindow = useCallback(
    (time: string, window: ChosenWindow | undefined) =>
      setChosen((before) => {
        const windows = new Map(before.get(tenant));
        if (window) windows.set(time, window);
        else windows.delete(time);
        return new Map(before).set(tenant, windows);
      }),
    [tenant],
  );
  const [taken, setTaken] = useState<ReadonlyMap<string, ReadonlySet<string>>>(
    new Map(),
  );
  const takePart = useCallback(
    (model: string, group: readonly string[], part: string) =>
      setTaken((before) => {
        const others = [...(before.get(model) ?? [])].filter(
          (one) => !group.includes(one),
        );
        return new Map(before).set(model, new Set([...others, part]));
      }),
    [],
  );
  const windows = chosen.get(tenant);
  const value = useMemo(
    () => ({
      scope,
      tenant,
      request,
      buyer,
      addToCart,
      goods,
      holds,
      guestRights,
      accountHref,
      windows: windows ?? new Map(),
      chooseWindow,
      reserved,
      taken,
      takePart,
    }),
    [
      scope,
      tenant,
      request,
      buyer,
      addToCart,
      goods,
      holds,
      guestRights,
      accountHref,
      windows,
      chooseWindow,
      reserved,
      taken,
      takePart,
    ],
  );
  return <Shop.Provider value={value}>{children}</Shop.Provider>;
}

/** Everything below shows the records of one reader: of a company the signed-in person belongs to, or of the person, who can open the orders. The shop decides which records those are. */
export function RecordReader({
  company,
  openOrder,
  onAdded,
  children,
}: {
  company?: string;
  openOrder?: (id: string) => void;
  /** Runs once an offer is in the cart, for a page that stands in front of it. */
  onAdded?: () => void;
  children: ReactNode;
}) {
  const shop = useOfferShop();
  const calls = useRef({ openOrder, onAdded });
  calls.current = { openOrder, onAdded };
  const opens = !!openOrder;
  const value = useMemo(
    () => ({
      ...shop,
      company,
      openOrder: opens
        ? (id: string) => calls.current.openOrder?.(id)
        : undefined,
      addToCart:
        shop.addToCart &&
        (async (items: OfferCartItemPayload[]) => {
          await shop.addToCart!(items);
          calls.current.onAdded?.();
        }),
    }),
    [shop, company, opens],
  );
  return <Shop.Provider value={value}>{children}</Shop.Provider>;
}

export function useOfferShop(): OfferShop {
  const shop = useContext(Shop);
  if (!shop) throw Error("Live offers require an OfferSession");
  return shop;
}

/** A product the shop sells in an offer only, for example because an offer lends it by the day, with the model to buy it in. None is named while nobody can buy such an offer. */
export type SoldInOffer = {
  id: string;
  model: string | null;
  timed: boolean;
};
type Listing = { models: ModelSummary[]; inOffers: SoldInOffer[] };

function useListing(shop: OfferShop | null, enabled: boolean) {
  const list = <Item,>(value: unknown) =>
    Array.isArray(value) ? (value as Item[]) : [];
  return useQuery<Listing>(
    ["offers", shop?.scope ?? "", "models"],
    async () => {
      const answer = (await shop!.request(
        "/store-api/commerce/models",
      )) as Partial<Listing> | null;
      const { locale } = shop!;
      return {
        models: list<ModelSummary>(answer?.models).map((model) =>
          locale ? { ...model, title: listedName(model, locale) } : model,
        ),
        inOffers: list<SoldInOffer>(answer?.inOffers),
      };
    },
    { staleMs: 15_000, enabled: enabled && !!shop },
  );
}

/** The published offers of the shop. */
export function useOfferModels(enabled = true) {
  const query = useListing(useOfferShop(), enabled);
  return { models: query.data?.models, error: query.status === "error" };
}

/** How the shop sells a product it does not sell on its own. A page without live offers around it, such as a preview in Studio, is told nothing. */
export function useSoldInOffer() {
  const { data } = useListing(useContext(Shop), true);
  return (product: string) => data?.inOffers.find(({ id }) => id === product);
}

/** What a page knows of a product it names a price for. */
type ShownProduct = Parameters<typeof pricedInOffer>[1] & {
  calculated_price?: { unitPrice: number };
};

/** Names a product at the price the cart will charge for it: beside what the cart holds or, where the shop sells it in an offer only, in the purchase of that offer. Every place that shows a price before the cart asks here. */
export function useShownPrice() {
  const shop = useContext(Shop);
  const { data } = useListing(shop, true);
  const soldInOffer = useSoldInOffer();
  return <T extends ShownProduct>(product: T): T & { unitPrice: number } => {
    const sold = soldInOffer(product.id);
    const model = data?.models.find(({ id }) => id === sold?.model);
    const shown = model ? pricedInOffer(model, product, shop?.goods) : product;
    return {
      ...shown,
      unitPrice: shown.calculated_price?.unitPrice ?? shown.price,
    };
  };
}

/** Products the lines name but the page has not loaded: by ID first, then by exact product number. */
function useLineProducts(models: ModelSummary[], known: OfferProduct[]) {
  const { scope, request } = useOfferShop();
  const has = (list: OfferProduct[], key: string) =>
    list.some((p) => p.id === key || p.product_number === key);
  const wanted = [
    ...new Set(
      models.flatMap((model) =>
        sellableLines(model).flatMap((line) => {
          const key = pricedBy(model, line);
          return key && !has(known, key) ? [key] : [];
        }),
      ),
    ),
  ];
  const query = useQuery<OfferProduct[]>(
    ["offers", scope, "products", ...wanted],
    async () => {
      const read = async (criteria: object) => {
        const answer = (await request("/store-api/product", criteria)) as {
          elements?: OfferProduct[];
        };
        return answer.elements ?? [];
      };
      const found = await read({ ids: wanted, limit: 100 });
      for (const key of wanted)
        if (!has(found, key))
          found.push(
            ...(await read({ search: key, limit: 25 })).filter(
              (p) => p.product_number === key,
            ),
          );
      return found;
    },
    { enabled: wanted.length > 0, staleMs: 15_000 },
  );
  return {
    products: wanted.length ? [...known, ...(query.data ?? [])] : known,
    loading: wanted.length > 0 && !query.data && query.status !== "error",
    /** The shop did not answer; that is not the same as a product it does not carry. */
    error: wanted.length > 0 && !query.data && query.status === "error",
  };
}

/** The offers `wanted` accepts together with the products that price their lines, for lists and comparisons. */
export function useOfferList(
  wanted: (model: ModelSummary) => boolean,
  enabled = true,
) {
  const { models, error } = useOfferModels(enabled);
  const offers = (models ?? []).filter(wanted);
  const lines = useLineProducts(offers, []);
  const failed = error || lines.error;
  return {
    offers,
    products: lines.products,
    loading: !failed && (!models || lines.loading),
    error: failed,
  };
}

/** One published offer with its products, windows and cart payload. */
export function useOffer(
  modelId: string,
  pageProducts: OfferProduct[],
  /** A product the merchant or shopper chose; it counts only where the model names none. */
  productId = "",
) {
  const shop = useOfferShop();
  const { models, error } = useOfferModels();
  const model = models?.find((m) => m.id === modelId);
  const { products, loading, ...found } = useLineProducts(
    model ? [model] : [],
    pageProducts,
  );
  const taken = shop.taken.get(modelId) ?? NONE;
  const lines = takenLines(model, taken);
  const times = bookedTimes(model, lines);
  const slots = readSlots(model);
  const sold = (line: CommitmentSpec) =>
    resolveLineProduct(model, line, products, productId);
  /** The product of a line at the price it has in a purchase with these parts. */
  const pricedWith = (parts: ReadonlySet<string>) => {
    const travels = purchaseTravels(model, parts, shop.goods, sold);
    return (line: CommitmentSpec) => {
      const product = sold(line);
      return product && pricedFor(product, travels);
    };
  };
  const productOf = pricedWith(taken);
  // Several times, or a reviewed composition, need their own reservation each.
  const reservesEach = times.length > 1 || !!model?.parameters?.composedOf;
  /** The chosen time; the first declared one stands for it only where the offer is sold with it. */
  const windowOf = (time: string): ChosenWindow | undefined =>
    shop.windows.get(time) ??
    (reservesEach ? undefined : slots[0] && { slot: slots[0] });
  // Every line is sold at the price of a product; the shop cannot sell an offer that lacks one.
  const missingProduct = lines.some((line) => !productOf(line));
  const build = (): OfferBuildResult => {
    if (missingProduct)
      return { items: [], blockedReason: "catalogProductRequired" };
    const first = times.length ? windowOf(times[0].key) : undefined;
    return buildOfferCartItems(
      model,
      shop.tenant,
      (line) => productOf(line)?.id,
      first?.slot,
      first?.id ?? "",
      statedMetering(model),
      reservesEach
        ? new Map(
            times.flatMap(({ key, lines }) => {
              const window = shop.windows.get(key);
              return window?.id
                ? lines.map(
                    (line) =>
                      [line, { slot: window.slot, id: window.id! }] as const,
                  )
                : [];
            }),
          )
        : undefined,
      taken,
    );
  };
  return {
    /** `missing`: the shop no longer publishes this offer. */
    status:
      error || found.error
        ? ("error" as const)
        : !models || loading
          ? ("loading" as const)
          : model
            ? ("ready" as const)
            : ("missing" as const),
    modelId,
    model,
    /** What the buyer gets with the purchase: every line outside the choices and those of the parts taken. */
    lines,
    /** The parts of which the buyer takes one, each with its lines. */
    choices: offerChoices(model).map((group) =>
      group.map((part) => ({
        part,
        lines: offerLines(model).filter((line) => isIn(line, part)),
        /** The products of the part at the price they have once it is taken. */
        productOf: pricedWith(
          new Set(
            [...taken].filter((one) => !group.includes(one)).concat(part),
          ),
        ),
        taken: taken.has(part),
        take: () => shop.takePart(modelId, group, part),
      })),
    ),
    /** What the shop adds by itself after the purchase. */
    later: laterLines(model),
    products,
    productOf,
    choosesProduct: lines.some((line) => productIsChoice(model, line)),
    missingProduct,
    times,
    slots,
    windowOf,
    /** The time a line is booked for. */
    slotOf: (line: CommitmentSpec) => {
      const time = times.find(({ lines }) => lines.includes(line.lineId));
      return time && windowOf(time.key)?.slot;
    },
    build,
    /** Puts the whole offer in the cart; reserved windows then belong to that cart. */
    add: shop.addToCart
      ? async (): Promise<OfferBuildResult> => {
          const built = build();
          if (!built.items.length) return built;
          await shop.addToCart!(built.items);
          times.forEach(({ key }) => {
            shop.reserved.delete(`${shop.tenant}:${key}`);
            shop.chooseWindow(key, undefined);
          });
          return built;
        }
      : undefined,
  };
}
export type Offer = ReturnType<typeof useOffer>;

type Capacity = {
  pool: { totalCapacity: number; unit: string } | null;
  allocations: Allocation[];
};
/** Live capacity of exactly one pool, and a way to reserve a time of it; `pool` is null when the shop has none under this key. `time` names the booked time where an offer has several of one pool. */
export function useCapacity(resource: string, time = resource) {
  const { scope, tenant, request, holds, chooseWindow, reserved } =
    useOfferShop();
  const cache = useQueryCache();
  const key = ["offers", scope, "capacity", resource];
  const query = useQuery<Capacity>(
    key,
    async () => {
      const answer = (await request(
        `/store-api/commerce/capacity/${encodeURIComponent(resource)}`,
      )) as Partial<Capacity> | null;
      return {
        pool: answer?.pool ?? null,
        allocations: answer?.allocations ?? [],
      };
    },
    { enabled: !!resource },
  );
  const total = query.data?.pool?.totalCapacity ?? 0;
  const own = `${tenant}:${time}`;
  /** What others hold: the shopper gives the own time back before taking another one. */
  const taken = () => {
    const all = query.data?.allocations ?? [];
    const mine = reserved.get(own)?.slot;
    const at = mine
      ? all.findIndex(
          (one) => one.startsAt === mine.startsAt && one.endsAt === mine.endsAt,
        )
      : -1;
    return all.map((one, index) =>
      index === at ? { ...one, quantity: one.quantity - 1 } : one,
    );
  };
  return {
    error: query.status === "error",
    loading: !!resource && !query.data && query.status !== "error",
    pool: query.data?.pool ?? null,
    remaining: (period: Period) => freeUnits(total, taken(), period),
    /** Reserves one unit for the cart in place of the time chosen before; the server decides and refuses a full window. */
    reserve: holds
      ? async (slot: DeclaredSlot) => {
          const before = reserved.get(own);
          try {
            if (before) {
              reserved.delete(own);
              chooseWindow(time, { slot });
              await holds.release(before.id);
            }
            const held = await holds.reserve({
              resourceKey: resource,
              startsAt: slot.startsAt,
              endsAt: slot.endsAt,
              quantity: 1,
            });
            reserved.set(own, { slot, id: held.id });
            chooseWindow(time, { slot, id: held.id });
          } finally {
            cache.invalidate(key);
          }
        }
      : undefined,
  };
}

/** The signed-in customer's own records, or those of the company the section stands for. A guest has the rights bought with the open cart and nothing else; a preview has nothing to read. */
export function useBuyerCommerce() {
  const {
    scope,
    locale = "",
    request,
    buyer,
    guestRights,
    company = "",
  } = useOfferShop();
  const guest = buyer === "guest" ? guestRights : undefined;
  const enabled = buyer === "customer" || guest !== undefined;
  const query = useQuery<BuyerCommerce>(
    ["offers", scope, "buyer", guest?.cart ?? "", company, locale],
    async () =>
      records(
        guest
          ? { entitlements: await guest.read() }
          : await request(
              withQuery("/store-api/account/commerce", {
                company: company || undefined,
              }),
            ),
      ),
    { enabled },
  );
  return {
    buyer,
    data: enabled ? query.data : undefined,
    loading: enabled && !query.data && query.status !== "error",
    error: enabled && query.status === "error",
  };
}
