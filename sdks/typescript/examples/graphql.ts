/** Example: a typed GraphQL client for the storefront (`/graphql`) and merchant (`/api/graphql`) endpoints. */
// Results are typed from `contracts/graphql/*.graphql`; failures raise the SDK's `VeyndoError`.
// Run with `VEYNDO_URL=... VEYNDO_SHOP=... [VEYNDO_KEY=...] node examples/graphql.ts`.
import { VeyndoError, type Problem } from "../src/index.ts";

declare const process: { env: Record<string, string | undefined> };

/** One GraphQL error; `extensions` is the same Problem the REST routes return, with `code` = kind in capitals. */
interface GraphQLError {
  message: string;
  path?: (string | number)[];
  extensions?: Partial<Problem> & { code?: string };
}

/** A typed document: the query text carries its result and variables types, like a generated `TypedDocumentNode`. */
interface TypedQuery<TData, TVariables extends Record<string, unknown> = Record<string, never>> {
  query: string;
  readonly __types?: { data: TData; variables: TVariables };
}
function typed<TData, TVariables extends Record<string, unknown> = Record<string, never>>(query: string): TypedQuery<TData, TVariables> {
  return { query };
}

interface GraphQLOptions {
  baseUrl: string;
  tenant: string;
  /** `/graphql` (storefront) or `/api/graphql` (merchant). */
  path?: "/graphql" | "/api/graphql";
  /** Merchant credential (personal session or integration key); keep it server-side. */
  bearer?: string;
  /** Storefront cart context from `cartCreate.token`. */
  contextToken?: string;
}

/** Sends one operation; any GraphQL error becomes a `VeyndoError` carrying its problems (partial data is not returned). */
async function request<TData, TVariables extends Record<string, unknown>>(
  options: GraphQLOptions,
  document: TypedQuery<TData, TVariables>,
  variables?: TVariables,
): Promise<TData> {
  const headers: Record<string, string> = { "content-type": "application/json", "x-tenant": options.tenant };
  if (options.bearer) headers.authorization = `Bearer ${options.bearer}`;
  if (options.contextToken) headers["sw-context-token"] = options.contextToken;
  const response = await fetch(options.baseUrl + (options.path ?? "/graphql"), {
    method: "POST",
    headers,
    body: JSON.stringify({ query: document.query, variables: variables ?? {} }),
  });
  const body = (await response.json()) as { data?: TData | null; errors?: unknown[] };
  // A refused HTTP request (authentication, rate limit) carries REST problems; a GraphQL error carries them as extensions.
  if (!response.ok) throw new VeyndoError(response.status, (body.errors ?? []) as Problem[], body);
  const errors = (body.errors ?? []) as GraphQLError[];
  if (errors.length) {
    const problems = errors.map((error): Problem => ({
      kind: error.extensions?.kind ?? "internal_error",
      retryable: error.extensions?.retryable ?? false,
      pointer: error.extensions?.pointer,
      currentRevision: error.extensions?.currentRevision,
      code: error.extensions?.code ?? "INTERNAL_ERROR",
      status: error.extensions?.status ?? response.status,
      detail: error.message,
    }));
    throw new VeyndoError(errors[0]?.extensions?.status ?? response.status, problems, body);
  }
  return body.data as TData;
}

/** Result types mirror `contracts/graphql/storefront.graphql`; select only what the page renders. */
interface ProductListing {
  products: {
    total: number | null;
    hasMore: boolean | null;
    nextCursor: string | null;
    facets: { properties: { name: string | null; values: { value: string | null; count: number | null }[] }[] } | null;
    elements: { id: string | null; name: string | null; price: number | null; currency: string | null }[];
  };
}
const productListing = typed<ProductListing, { search?: string; after?: string }>(`
  query Listing($search: String, $after: String) {
    products(input: { search: $search, after: $after, limit: 12, facets: true }) {
      total hasMore nextCursor
      facets { properties { name values { value count } } }
      elements { id name price currency }
    }
  }`);

interface CartLines {
  cartAddItems: { token: string | null; revision: number | null; price: { totalMinor: string | null; currency: string | null } | null };
}
const addToCart = typed<CartLines, { items: { productId: string; quantity: number }[] }>(`
  mutation Add($items: [CartItemInput!]!) {
    cartAddItems(items: $items) { token revision price { totalMinor currency } }
  }`);

interface MerchantStock {
  products: { elements: { id: string | null; stock: number | null; price: number | null; categories: { id: string | null }[] }[] };
}
const merchantStock = typed<MerchantStock, { lowStock: boolean }>(`
  query Stock($lowStock: Boolean) {
    products(input: { lowStock: $lowStock, limit: 20 }) { elements { id stock price categories { id } } }
  }`);

const shop = {
  baseUrl: process.env.VEYNDO_URL ?? "https://api.veyndo.ai",
  tenant: process.env.VEYNDO_SHOP ?? "lumen-story-lab-15-o-98aa4751fa",
};

try {
  const page = await request(shop, productListing, { search: "lamp" });
  for (const product of page.products.elements) console.log(product.id, product.name, product.price, product.currency);

  const { cartCreate } = await request(shop, typed<{ cartCreate: { token: string } }>("mutation { cartCreate { token } }"));
  const first = page.products.elements[0]?.id;
  if (first) {
    const cart = await request({ ...shop, contextToken: cartCreate.token }, addToCart, { items: [{ productId: first, quantity: 1 }] });
    console.log("cart total", cart.cartAddItems.price?.totalMinor, cart.cartAddItems.price?.currency);
  }

  if (process.env.VEYNDO_KEY) {
    const merchant = { ...shop, path: "/api/graphql" as const, bearer: process.env.VEYNDO_KEY };
    const low = await request(merchant, merchantStock, { lowStock: true });
    console.log(JSON.stringify(low.products.elements, null, 2));
  }
} catch (error) {
  if (error instanceof VeyndoError) console.error(error.status, error.kind, error.message, error.problems[0]?.pointer);
  else throw error;
}
