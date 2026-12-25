/** Storefront-kit parts placed on site pages: placeable contracts, product resolution and the server schema catalogue. */
import {
  capacitySlot,
  entitlementList,
  offerBundle,
  productCard,
  productSummary,
  recordList,
  usageMeter,
  type AnyPart,
} from "../../../frontend/src/kit/storefront";
import { productURL } from "../../../components/catalog/ui/storefront/catalog/product-url";
import { useShownPrice } from "../../../frontend/src/shared/commerce/offer-session";
import { mediaImage } from "../../../frontend/src/shared/media/product-media";
import type { Block, PartRef } from "./model";
import type { SiteProduct } from "./Renderer";
import { cinematicSchemas, isCinematic } from "./cinematic/elements";
import CinematicElement from "./cinematic/CinematicElement";
import OfferPart, { type OfferConfig } from "./OfferPart";

/** Parts a merchant can place on a page across catalog and modular commerce models. */
export const siteParts: readonly AnyPart[] = [
  productCard,
  productSummary,
  offerBundle,
  capacitySlot,
  entitlementList,
  usageMeter,
  recordList,
];
export const sitePart = (id: string) => siteParts.find((p) => p.id === id);

/** A part block with the part's default configuration, or a given one. */
export function newPartRef(part: AnyPart, config: object = {}): PartRef {
  const parsed = part.parseConfig(config);
  const defaults = parsed.ok ? (parsed.config as Record<string, unknown>) : {};
  return { id: part.id, version: part.version, config: { ...defaults } };
}

type Schema = { properties?: Record<string, { format?: string }> };
/** Configuration fields holding product IDs (`format: product-id`). */
export function productFields(part: AnyPart): string[] {
  const schema = part.configSchema() as Schema;
  return Object.entries(schema.properties ?? {})
    .filter(([, spec]) => spec.format === "product-id")
    .map(([field]) => field);
}
/** Product IDs inside a cinematic configuration: hotspots, spotlights and product buttons. */
export function cinematicProducts(config: unknown): string[] {
  const found: string[] = [];
  const walk = (value: unknown, key?: string) => {
    if (Array.isArray(value)) value.forEach((v) => walk(v));
    else if (value && typeof value === "object") {
      const v = value as Record<string, unknown>;
      if (v.kind === "product" && typeof v.target === "string")
        found.push(v.target);
      for (const [k, inner] of Object.entries(v)) walk(inner, k);
    } else if (key === "productId" && typeof value === "string" && value)
      found.push(value);
  };
  walk(config);
  return [...new Set(found)];
}
/** Product IDs a part block refers to, for bounded catalogue resolution. */
export function partProducts(block: Block): string[] {
  if (block.part && isCinematic(block.part.id))
    return cinematicProducts(block.part.config);
  const part = block.part && sitePart(block.part.id);
  if (!part || !block.part) return [];
  return productFields(part)
    .map((field) => block.part!.config[field])
    .filter((id): id is string => typeof id === "string" && !!id);
}

/** What the server validates: version and configuration JSON Schema per placeable part and cinematic element. */
export function serverSchemas() {
  return {
    ...Object.fromEntries(
      siteParts.map((part) => [
        part.id,
        { version: part.version, config: part.configSchema() },
      ]),
    ),
    ...cinematicSchemas(),
  };
}

/** Resolves a placed part with live shop data; renders nothing until the data is valid. */
export function SitePart({
  block,
  products,
  language,
  mainLocale = language,
  preview = false,
  channel = "default",
  onAdd,
  onProduct,
}: {
  channel?: string;
  block: Block;
  products: SiteProduct[];
  language: string;
  mainLocale?: string;
  preview?: boolean;
  onAdd?: (id: string, quantity?: number) => void;
  onProduct?: (id: string) => void;
}) {
  const shownPrice = useShownPrice();
  if (block.part && isCinematic(block.part.id))
    return (
      <CinematicElement
        id={block.part.id}
        config={block.part.config}
        products={products}
        language={language}
        mainLocale={mainLocale}
        preview={preview}
        channel={channel}
        onAdd={onAdd}
        onProduct={onProduct}
      />
    );
  const part = block.part && sitePart(block.part.id);
  if (!part || !block.part) return null;
  const config = part.parseConfig(block.part.config);
  if (!config.ok) return null;
  if (block.part.id !== "product-card" && block.part.id !== "product-summary")
    return (
      <OfferPart
        id={block.part.id}
        config={config.config as OfferConfig}
        products={products}
        language={language}
        onAdd={onAdd}
      />
    );
  const settings = config.config as { productId?: string; priceKind?: string };
  const p = products.find((product) => product.id === settings.productId);
  if (!p) return null;
  const props = part.parse({
    locale: language,
    priceKind: settings.priceKind,
    product: {
      id: p.id,
      name: p.name,
      url: productURL(p),
      image: mediaImage(p.media) || undefined,
      price: shownPrice(p).unitPrice,
      currency: p.currency ?? "EUR",
      stock: p.stock ?? 0,
      description: p.description || undefined,
    },
  });
  if (!props.ok) return null;
  const Component = part.Component;
  return (
    <Component
      {...(props.props as object)}
      onAddToCart={
        onAdd
          ? (detail: { productId: string; quantity: number }) =>
              onAdd(detail.productId, detail.quantity)
          : undefined
      }
    />
  );
}

/** Vocabulary keys of placeable parts and their configuration fields. */
export const partWords = {
  "product-card": ["partProductCard", "partProductCardHint"],
  "product-summary": ["partProductSummary", "partProductSummaryHint"],
  "offer-bundle": ["partOfferBundle", "partOfferBundleHint"],
  "capacity-slot": ["partCapacitySlot", "partCapacitySlotHint"],
  "entitlement-list": ["partEntitlementList", "partEntitlementListHint"],
  "usage-meter": ["partUsageMeter", "partUsageMeterHint"],
  "record-list": ["partRecordList", "partRecordListHint"],
} as const satisfies Record<string, readonly [string, string]>;
/** The vocabulary key that names a section without its own heading: the placed part, else the kind of section. */
export const blockWord = (block: Pick<Block, "kind" | "part">) =>
  block.part && block.part.id in partWords
    ? partWords[block.part.id as keyof typeof partWords][0]
    : block.kind;
export const partFieldWords = {
  productId: "partProduct",
  priceKind: "partPriceKind",
  modelId: "partOffer",
  lineId: "partOfferLine",
  resourceKey: "partPool",
  holderLabel: "partHeading",
  heading: "partHeading",
  recordKind: "partRecordKind",
  periodKey: "partPeriod",
} as const;
export const partChoiceWords = {
  gross: "partGross",
  net: "partNet",
  rentals: "partRentals",
  bookings: "partBookings",
  agreements: "partAgreements",
  payouts: "partPayouts",
  appointments: "partAppointments",
} as const;
