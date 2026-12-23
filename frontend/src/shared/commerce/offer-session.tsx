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
import { useQuery, useQueryCache } from "../../kit/query";
import type { RequestFn } from "../api/types";
import { freeUnits, type Allocation, type Period } from "./capacity";
import {
  bookableResources,
  buildOfferCartItems,
  offerLines,
  pricedBy,
  productIsChoice,
  statedMetering,
  readSlots,
  resolveLineProduct,
  type CatalogProductOption,
  type CommitmentSpec,
  type DeclaredSlot,
  type ModelSummary,
  type OfferBuildResult,
  type OfferCartItemPayload,
} from "./offer-model";

export type OfferProduct = CatalogProductOption & { currency?: string };

/** A chosen window; it carries an allocation once the shop reserved it. */
export type ChosenWindow = { slot: DeclaredSlot; id?: string };

/** One access right as `/store-api/account/commerce` shows it to its owner. */
export type BuyerEntitlement = {
  id: string;
  orderId: string;
  subjectId: string;
  state: "pending" | "active" | "suspended" | "revoked" | "expired";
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
export type BuyerCommerce = {
  entitlements: BuyerEntitlement[];
  usage: BuyerUsage[];
};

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
  request: RequestFn;
  /** `preview` only reads: a designer neither reserves nor buys, and has no records of its own. */
  buyer: "customer" | "guest" | "preview";
  addToCart?: (items: OfferCartItemPayload[]) => Promise<void>;
  /** Holds times for the shopper's cart, which opens with the first one; a preview has no cart. */
  holds?: CapacityHolds;
  /** Reads what a guest bought with the open cart; the caller proves the cart with its token. */
  guestRights?: { cart: string; read: () => Promise<BuyerEntitlement[]> };
  /** Where the shopper signs in for steps a page on another origin cannot do; the storefront itself does them. */
  accountHref?: (profile: string) => string;
  windows: ReadonlyMap<string, ChosenWindow>;
  chooseWindow: (resource: string, window: ChosenWindow | undefined) => void;
  /** Reservations no cart line stands for yet, by pool. */
  reserved: Map<string, string>;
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
  holds,
  guestRights,
  accountHref,
  children,
}: Omit<OfferShop, "windows" | "chooseWindow" | "reserved"> & {
  children: ReactNode;
}) {
  const reserved = useRef(new Map<string, string>()).current;
  const [chosen, setChosen] = useState<
    ReadonlyMap<string, ReadonlyMap<string, ChosenWindow>>
  >(new Map());
  const chooseWindow = useCallback(
    (resource: string, window: ChosenWindow | undefined) =>
      setChosen((before) => {
        const windows = new Map(before.get(tenant));
        if (window) windows.set(resource, window);
        else windows.delete(resource);
        return new Map(before).set(tenant, windows);
      }),
    [tenant],
  );
  const windows = chosen.get(tenant);
  const value = useMemo(
    () => ({
      scope,
      tenant,
      request,
      buyer,
      addToCart,
      holds,
      guestRights,
      accountHref,
      windows: windows ?? new Map(),
      chooseWindow,
      reserved,
    }),
    [
      scope,
      tenant,
      request,
      buyer,
      addToCart,
      holds,
      guestRights,
      accountHref,
      windows,
      chooseWindow,
      reserved,
    ],
  );
  return <Shop.Provider value={value}>{children}</Shop.Provider>;
}

export function useOfferShop(): OfferShop {
  const shop = useContext(Shop);
  if (!shop) throw Error("Live offers require an OfferSession");
  return shop;
}

/** The published offers of the shop. */
export function useOfferModels(enabled = true) {
  const { scope, request } = useOfferShop();
  const query = useQuery<ModelSummary[]>(
    ["offers", scope, "models"],
    async () => {
      const answer = (await request("/store-api/commerce/models")) as {
        models?: ModelSummary[];
      } | null;
      return Array.isArray(answer?.models) ? answer.models : [];
    },
    { staleMs: 15_000, enabled },
  );
  return { models: query.data, error: query.status === "error" };
}

/** Products the lines name but the page has not loaded: by ID first, then by exact product number. */
function useLineProducts(models: ModelSummary[], known: OfferProduct[]) {
  const { scope, request } = useOfferShop();
  const has = (list: OfferProduct[], key: string) =>
    list.some((p) => p.id === key || p.product_number === key);
  const wanted = [
    ...new Set(
      models.flatMap((model) =>
        offerLines(model).flatMap((line) => {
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
  const lines = offerLines(model);
  const resources = bookableResources(model);
  const slots = readSlots(model);
  const productOf = (line: CommitmentSpec) =>
    resolveLineProduct(model, line, products, productId);
  const windowOf = (resource: string): ChosenWindow | undefined =>
    shop.windows.get(resource) ?? (slots[0] && { slot: slots[0] });
  // Every line is sold at the price of a product; the shop cannot sell an offer that lacks one.
  const missingProduct = lines.some((line) => !productOf(line));
  const build = (): OfferBuildResult => {
    if (missingProduct)
      return { items: [], blockedReason: "catalogProductRequired" };
    const first = resources.length ? windowOf(resources[0]) : undefined;
    return buildOfferCartItems(
      model,
      shop.tenant,
      (line) => productOf(line)?.id,
      first?.slot,
      first?.id ?? "",
      statedMetering(model),
      // Several pools, or a reviewed composition, need their own reservation each.
      resources.length > 1 || model?.parameters?.composedOf
        ? new Map(
            resources.flatMap((resource) => {
              const window = shop.windows.get(resource);
              return window?.id
                ? [[resource, { slot: window.slot, id: window.id }] as const]
                : [];
            }),
          )
        : undefined,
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
    lines,
    products,
    productOf,
    choosesProduct: lines.some((line) => productIsChoice(model, line)),
    missingProduct,
    resources,
    slots,
    windowOf,
    build,
    /** Puts the whole offer in the cart; reserved windows then belong to that cart. */
    add: shop.addToCart
      ? async (): Promise<OfferBuildResult> => {
          const built = build();
          if (!built.items.length) return built;
          await shop.addToCart!(built.items);
          resources.forEach((resource) => {
            shop.reserved.delete(`${shop.tenant}:${resource}`);
            shop.chooseWindow(resource, undefined);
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
/** Live capacity of exactly one pool; `pool` is null when the shop has none under this key. */
export function useCapacity(resource: string) {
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
  return {
    error: query.status === "error",
    loading: !!resource && !query.data && query.status !== "error",
    pool: query.data?.pool ?? null,
    remaining: (period: Period) =>
      freeUnits(total, query.data?.allocations ?? [], period),
    /** Reserves one unit for the cart in place of the time chosen before; the server decides and refuses a full window. */
    reserve: holds
      ? async (slot: DeclaredSlot) => {
          const pool = `${tenant}:${resource}`;
          const before = reserved.get(pool);
          try {
            if (before) {
              reserved.delete(pool);
              chooseWindow(resource, { slot });
              await holds.release(before);
            }
            const held = await holds.reserve({
              resourceKey: resource,
              startsAt: slot.startsAt,
              endsAt: slot.endsAt,
              quantity: 1,
            });
            reserved.set(pool, held.id);
            chooseWindow(resource, { slot, id: held.id });
          } finally {
            cache.invalidate(key);
          }
        }
      : undefined,
  };
}

/** The signed-in customer's own access rights and usage. A guest has the rights bought with the open cart and no usage; a preview has nothing to read. */
export function useBuyerCommerce() {
  const { scope, request, buyer, guestRights } = useOfferShop();
  const guest = buyer === "guest" ? guestRights : undefined;
  const enabled = buyer === "customer" || guest !== undefined;
  const query = useQuery<BuyerCommerce>(
    ["offers", scope, "buyer", guest?.cart ?? ""],
    async () => {
      if (guest) return { entitlements: await guest.read(), usage: [] };
      const answer = (await request(
        "/store-api/account/commerce",
      )) as Partial<BuyerCommerce> | null;
      return {
        entitlements: answer?.entitlements ?? [],
        usage: answer?.usage ?? [],
      };
    },
    { enabled },
  );
  return {
    buyer,
    data: enabled ? query.data : undefined,
    loading: enabled && !query.data && query.status !== "error",
    error: enabled && query.status === "error",
  };
}
