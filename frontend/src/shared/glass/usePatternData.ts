/** Loads the records the shown interface patterns name, from the endpoints that own them, and keeps every missing answer apart from an empty one. */
import { useQuery, useQueryCache, type QueryKey } from "../../kit/query";
import {
  createHeadlessEisBridge,
  minorUnitDigits,
  withQuery,
  type ApiPath,
  type HeadlessApproval,
  type HeadlessRequest,
} from "../../kit/api";
import {
  summarizeOffer,
  type Amount,
  type OfferSummary,
} from "../commerce/offer-summary";
import { useOfferList, type OfferProduct } from "../commerce/offer-session";
import { optionText } from "../content/option-labels";
import {
  PATTERNS,
  type PatternSource,
  type UniversalPatternId,
} from "./pattern-catalog";
import {
  readAgreement,
  readOrder,
  readRecords,
  readStatement,
  readUsage,
  ready,
  type AgreementView,
  type CountedKind,
  type OrderHistory,
  type PatternData,
  type PoolList,
  type ProductDetail,
  type Quote,
  type RecordKind,
  type RecordList,
  type Source,
  type Statement,
  type UsageList,
} from "./pattern-data";

const ROOT = "patterns";
/** More pools than this are not laid out side by side. */
const POOLS = 12;
/** Pages of usage a trend reads at most; the lists show the first one. */
const TREND_PAGES = 10;
const statusOf = (error: unknown) => (error as { status?: number })?.status;
const messageOf = (error: unknown) =>
  error instanceof Error ? error.message : String(error);
type Json = Record<string, any>;

function useSource<T>(
  key: QueryKey,
  wanted: boolean,
  load: () => Promise<T>,
): Source<T> {
  const query = useQuery<T>([ROOT, ...key], load, {
    enabled: wanted,
    staleMs: 5_000,
  });
  if (query.status === "error")
    return statusOf(query.error) === 403
      ? { state: "withheld" }
      : { state: "failed", reason: messageOf(query.error) };
  return query.data === undefined ? { state: "loading" } : ready(query.data);
}

const major = (price: number, unit: string): Amount => ({
  minor: Math.round(price * 10 ** minorUnitDigits(unit)),
  unit,
});

/** The answer of `/store-api/product/{id}` as variants and quantity prices. */
function readProduct(detail: Json): ProductDetail {
  const product = detail.product as Json;
  const unit: string =
    detail.currencyContext?.code ?? product.currency ?? "EUR";
  return {
    id: product.id,
    name: product.name,
    variants: ((detail.variants ?? []) as Json[]).map((variant) => ({
      id: variant.id,
      label: optionText(variant) || variant.name,
      price: major(variant.calculated_price?.unitPrice ?? variant.price, unit),
      stock: variant.stock,
    })),
    tiers: ((detail.calculatedPrices ?? []) as Json[]).map((tier) => ({
      quantity: tier.quantity,
      price: major(tier.price.unitPrice, unit),
      discountPercent: tier.discountPercent ?? 0,
    })),
  };
}

export type PatternLoad = {
  data: PatternData;
  /** The offers the search and the filters leave, and the chosen one among them. */
  found: OfferSummary[];
  offer?: OfferSummary;
  /** Reads every shown source again, after something was carried out. */
  refresh: () => void;
  /** The agreement behind a record, under the ID its actions and ledger use. */
  findAgreement: (id: string) => Promise<AgreementView>;
  /** Adds a comment to the order of the agreement; fails with the reason of the shop. */
  addComment: (text: string) => Promise<void>;
};

/**
 * `agreementId` is the agreement in view. `modelId` is the business in view: its offer counts even while the shop has
 * not published an own model. The approvals and the latest quote belong to the workspace, which acts for the person.
 */
export function usePatternData({
  patterns,
  request,
  principalId,
  agreementId,
  modelId = "",
  matches,
  offerId,
  productId,
  recordKind,
  approvals,
  quote,
}: {
  patterns: readonly UniversalPatternId[];
  request: HeadlessRequest;
  principalId?: string;
  agreementId: string;
  modelId?: string;
  matches: (offer: OfferSummary) => boolean;
  /** The chosen offer; the business in view counts until somebody chooses. */
  offerId: string;
  productId: string;
  recordKind: RecordKind;
  approvals: readonly HeadlessApproval[];
  quote: Quote | null;
}): PatternLoad {
  const cache = useQueryCache();
  const needs = new Set<PatternSource>(
    patterns.flatMap((id) => PATTERNS[id].sources),
  );
  const get = (path: ApiPath) =>
    request(path, undefined, "GET") as Promise<any>;
  const list = (
    kind: RecordKind | "usage" | "pools",
    limit = 100,
    after?: string,
  ) =>
    get(
      withQuery(`/api/merchant/commerce/records/${kind}`, {
        limit,
        ...(after ? { after } : {}),
      }),
    );

  const active = useSource<string[]>(
    ["active"],
    needs.has("offers"),
    async () =>
      (
        ((await get("/api/merchant/commerce/models/active")) as Json).models ??
        []
      ).map((model: Json) => model.id),
  );
  const running = active.state === "ready" ? active.value : [];
  const published = useOfferList(
    (model) =>
      model.source !== "builtin" ||
      model.id === modelId ||
      running.includes(model.id),
    needs.has("offers"),
  );
  const products = async (criteria: object) =>
    (((await request("/store-api/product", criteria, "POST")) as Json)
      .elements ?? []) as OfferProduct[];
  const picked = useSource<OfferProduct[]>(
    ["picked", productId],
    needs.has("offers") && !!productId,
    () => products({ ids: [productId], limit: 1 }),
  );
  const offers = published.offers.map((model) =>
    summarizeOffer(
      model,
      picked.state === "ready"
        ? [...published.products, ...picked.value]
        : published.products,
      model.id === offerId ? productId : "",
    ),
  );
  const found = offers.filter(matches);
  const offer =
    found.find((one) => one.id === (offerId || modelId)) ?? found[0];
  const shownProduct =
    (offer?.openProduct && productId) || offer?.productId || "";
  const product = useSource<ProductDetail>(
    ["product", shownProduct],
    needs.has("product") && !!shownProduct,
    async () =>
      readProduct(
        await get(`/store-api/product/${encodeURIComponent(shownProduct)}`),
      ),
  );
  const choices = useSource<{ id: string; name: string }[]>(
    ["choices"],
    needs.has("product") && !!offer?.openProduct,
    async () =>
      (await products({ limit: 50 })).map(({ id, name }) => ({ id, name })),
  );
  const windows = useSource<PoolList>(
    ["windows"],
    needs.has("windows"),
    async () => {
      const page = (await list("pools", POOLS)) as Json;
      const pools = await Promise.all(
        (page.elements as Json[]).map(async (pool) => {
          const held = (await get(
            `/store-api/commerce/capacity/${encodeURIComponent(pool.resourceKey)}`,
          )) as Json;
          return {
            resourceKey: pool.resourceKey,
            total: held.pool?.totalCapacity ?? pool.totalCapacity,
            unit: pool.unit,
            windows: held.allocations ?? [],
          };
        }),
      );
      return { pools, total: page.total ?? pools.length };
    },
  );
  const useRecords = (kind: RecordKind, wanted: boolean) =>
    useSource<RecordList>(["records", kind], wanted, async () =>
      readRecords(kind, await list(kind)),
    );
  const findAgreement = async (id: string) =>
    readAgreement(
      await get(`/api/merchant/commerce/agreements/${encodeURIComponent(id)}`),
    );
  const agreement = useSource<AgreementView>(
    ["agreement", agreementId],
    (needs.has("agreement") || needs.has("order")) && !!agreementId,
    () => findAgreement(agreementId),
  );
  const statement = useSource<Statement>(
    ["statement", agreementId, principalId ?? ""],
    needs.has("statement") && !!agreementId,
    async () =>
      readStatement(
        (
          await createHeadlessEisBridge(request).queryVerb(
            "read_ledger_statement",
            { agreementId },
            principalId,
          )
        ).result,
      ),
  );
  const orderId =
    agreement.state === "ready" ? (agreement.value.orderId ?? "") : "";
  const order = useSource<OrderHistory | null>(
    ["order", orderId],
    needs.has("order") && !!orderId,
    async () => {
      try {
        return readOrder(
          await get(`/api/merchant/orders/${encodeURIComponent(orderId)}`),
        );
      } catch (error) {
        // An agreement made without an order names its own record; there is no order to show.
        if (statusOf(error) === 404) return null;
        throw error;
      }
    },
  );
  const usagePages = patterns.includes("trend_chart") ? TREND_PAGES : 1;
  const usage = useSource<UsageList>(
    ["usage", usagePages],
    needs.has("usage"),
    async () => {
      const pages = [(await list("usage")) as Json];
      while (pages.length < usagePages && pages.at(-1)!.nextCursor)
        pages.push(await list("usage", 100, pages.at(-1)!.nextCursor));
      return readUsage(pages);
    },
  );
  const totals = useSource<Partial<Record<CountedKind, number>>>(
    ["totals"],
    needs.has("totals"),
    async () =>
      ((await get("/api/merchant/commerce/overview")) as Json).totals ?? {},
  );
  const chosen = <T>(source: Source<T>): Source<T> =>
    agreementId ? source : { state: "unchosen" };
  const refresh = () => {
    cache.invalidate([ROOT]);
    cache.invalidate(["offers"]);
  };
  return {
    data: {
      offers: published.error
        ? { state: "failed", reason: "" }
        : published.loading ||
            active.state === "loading" ||
            (productId && picked.state === "loading")
          ? { state: "loading" }
          : ready(offers),
      product: published.loading
        ? { state: "loading" }
        : shownProduct
          ? product
          : ready(null),
      choices: choices.state === "ready" ? choices.value : [],
      windows,
      reservations: useRecords("reservations", needs.has("reservations")),
      records: useRecords(recordKind, needs.has("records")),
      agreements: useRecords("agreements", needs.has("agreements")),
      agreement: chosen(agreement),
      statement: chosen(statement),
      order: chosen(
        agreement.state !== "ready" ? agreement : orderId ? order : ready(null),
      ),
      usage,
      totals,
      approvals: ready(approvals),
      quote: ready(quote),
    },
    found,
    offer,
    refresh,
    findAgreement,
    addComment: async (text) => {
      if (order.state !== "ready" || !order.value) return;
      await request(
        `/api/merchant/orders/${encodeURIComponent(order.value.id)}/notes`,
        { revision: order.value.revision, text },
        "POST",
      );
      cache.invalidate([ROOT, "order"]);
    },
  };
}
