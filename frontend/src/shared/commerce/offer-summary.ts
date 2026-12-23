/** Published offers reduced to what lists, comparisons and price tables show: lines with the price of the product each sells, tariffs, times and pools. */
import { minorUnitDigits } from "../../kit/api";
import {
  bookableResources,
  offerLines,
  productIsChoice,
  readSlots,
  resolveLineProduct,
  unknownCommitments,
  type CommitmentSpec,
  type DeclaredSlot,
  type ModelSummary,
  type UsageTariff,
} from "./offer-model";
import type { OfferProduct } from "./offer-session";

/** An exact amount: minor units of a currency. */
export type Amount = { minor: number; unit: string };

export type OfferLineSummary = {
  id: string;
  label: string;
  commitment: CommitmentSpec["commitment"];
  charge: CommitmentSpec["charge"];
  /** Left out when no product prices the line. */
  price?: Amount;
  tariff?: UsageTariff;
  productId?: string;
};

export type OfferSummary = {
  id: string;
  version: string;
  title: string;
  lines: OfferLineSummary[];
  /** The sum of the priced lines; left out when none has a price, a product is missing or they differ in currency. */
  total?: Amount;
  /** The tax rates the prices of the lines contain, in percent. */
  taxRates: number[];
  slots: DeclaredSlot[];
  pools: string[];
  /** The product whose variants and quantity prices belong to the offer. */
  productId?: string;
  /** The offer leaves the product to the shopper. */
  openProduct: boolean;
  /** Commitments no surface knows; the offer cannot be sold here. */
  unknown: string[];
};

/** A price as the shop shows it, in exact minor units. */
export function productAmount(product: OfferProduct): Amount {
  const unit = product.currency ?? "EUR";
  return {
    minor: Math.round(product.price * 10 ** minorUnitDigits(unit)),
    unit,
  };
}

export function sumOf(amounts: readonly Amount[]): Amount | undefined {
  const [first] = amounts;
  if (!first || amounts.some((amount) => amount.unit !== first.unit)) return;
  return {
    minor: amounts.reduce((sum, amount) => sum + amount.minor, 0),
    unit: first.unit,
  };
}

/** `chosen` is a product picked for an offer that leaves it open; an offer that names one ignores it. */
export function summarizeOffer(
  model: ModelSummary,
  products: OfferProduct[],
  chosen = "",
): OfferSummary {
  const taxRates = new Set<number>();
  let incomplete = false;
  const lines = offerLines(model).map((line): OfferLineSummary => {
    const open = productIsChoice(model, line);
    const product =
      open && !chosen
        ? undefined
        : resolveLineProduct(model, line, products, chosen);
    if (product?.tax_rate !== undefined) taxRates.add(product.tax_rate);
    // Every line is sold at the price of a product; the shop cannot sell an offer that lacks one.
    if (!product) incomplete = true;
    return {
      id: line.lineId,
      label: product?.name ?? line.resourceKey ?? line.lineId,
      commitment: line.commitment,
      charge: line.charge,
      ...(product
        ? { price: productAmount(product), productId: product.id }
        : {}),
      ...(line.tariff ? { tariff: line.tariff } : {}),
    };
  });
  return {
    id: model.id,
    version: model.version ?? "",
    title: model.title || model.id,
    lines,
    total: incomplete
      ? undefined
      : sumOf(lines.flatMap((line) => line.price ?? [])),
    taxRates: [...taxRates],
    slots: readSlots(model),
    pools: bookableResources(model),
    productId: lines.find((line) => line.productId)?.productId,
    openProduct: offerLines(model).some((line) => productIsChoice(model, line)),
    unknown: unknownCommitments(model),
  };
}
