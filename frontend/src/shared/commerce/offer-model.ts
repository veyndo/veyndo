/** Compiled offers as every storefront surface reads them: line products, capacity windows, usage terms and exact cart payloads, without filling in a missing term or product. */
import { windowText } from "../../kit/storefront";

/** Every kind of commitment a surface can show and sell. */
export const COMMITMENT_KINDS = [
  "deliver",
  "loan_and_return",
  "reserve_window",
  "grant_access",
  "provide_service",
  "meter_usage",
  "split_settlement",
  "quote_agreement",
] as const;
export type CommitmentKindName = (typeof COMMITMENT_KINDS)[number];

export type CommitmentChargeName = "once" | "recurring" | "usage" | "milestone";

/** What metered usage of a line costs per period, in minor units; the amounts include tax unless the tariff says `net`. */
export type UsageTariff = {
  unit?: string;
  currency?: string;
  taxBasis?: "net" | "gross";
  baseMinor?: number;
  includedUnits?: number;
  minorPerUnit: number;
  capMinor?: number;
};

export type CommitmentSpec = {
  lineId: string;
  commitment: CommitmentKindName;
  charge: CommitmentChargeName;
  period?: string;
  timing?: "advance" | "arrears";
  resourceType:
    | "catalog_product"
    | "capacity_window"
    | "entitlement"
    | "service_milestone"
    | "meter"
    | "agreement"
    | "none";
  resourceKey?: string;
  requiresSlot?: boolean;
  tariff?: UsageTariff | null;
};

export type CompiledOfferPlan = {
  profileId: string;
  profileVersion: string;
  authority: "declared_model" | "undeclared";
  requiresCatalogProduct: boolean;
  lines: CommitmentSpec[];
  /** The groups of parts of which a buyer takes exactly one; the lines of a part carry its name in front. */
  choices?: string[][];
  /** The parts the shop adds after the purchase; nobody orders their lines. */
  later?: string[];
  /** The lines that use one booking together. */
  sameBooking?: string[][];
};

export type ModelSummary = {
  id: string;
  /** The version the shop sells now; a cart line has to name exactly this one. */
  offer?: { id: string; version: number };
  version?: string;
  /** What the shop calls its offer in the reader's language, else the name of the model. */
  title: string;
  /** The title is a name the shop gave the offer. */
  named?: boolean;
  description?: string | null;
  source: string;
  /** The shop published or switched on this model; the other built-in ones are only a choice it has. */
  published?: boolean;
  /** Whether the reader can buy it now: its products are for sale and its times have a place. Only the server knows; one of the release before says nothing. */
  buyable?: boolean;
  /** The lines that sell a download, by their ID. Only the server knows the products without asking for them; one of the release before says nothing. */
  digitalLines?: string[];
  capabilities?: string[];
  commitments?: CommitmentSpec[];
  parameters?: Record<string, unknown>;
  offerPlan?: CompiledOfferPlan | null;
};

export type DeclaredSlot = {
  id: string;
  label: string;
  startsAt: number;
  endsAt: number;
};

/** A reserved window of one capacity pool. */
export type Booking = { slot: DeclaredSlot; id: string };

/** The usage terms a model declares; consumption itself is only ever read from the buyer's records. */
export type MeteringTerms = { unit: string; included: number };

export type OfferCartItemPayload = {
  referencedId: string;
  quantity: number;
  offer: {
    lineId: string;
    offerId: string;
    offerVersion: number;
    subject: {
      tenant: string;
      source: string;
      resourceType: string;
      id: string;
      version: string;
    };
    commitment:
      | {
          kind:
            | "deliver"
            | "grant_access"
            | "reserve_window"
            | "loan_and_return"
            | "process_usage";
        }
      | { kind: "custom"; code: string };
    charge:
      | { kind: "once" }
      | { kind: "milestone"; schedule: string }
      | { kind: "recurring"; period: string; timing: "advance" | "arrears" }
      | {
          kind: "metered";
          unit: string;
          included: number;
          timing: "advance" | "arrears";
        };
    term?: { startEpochSecs: number; endEpochSecs: number };
  };
};

export type OfferBuildResult = {
  items: OfferCartItemPayload[];
  blockedReason?:
    | "undeclaredOffer"
    | "commitmentUnknown"
    | "slotRequiredForCart"
    | "catalogProductRequired"
    | "choiceRequired";
};

export type CatalogProductOption = {
  id: string;
  product_number?: string;
  name: string;
  price: number;
  /** Percent of tax the price of a shopper without an account contains. */
  tax_rate?: number;
  extra?: { digital?: boolean };
} & PriceElsewhere<{ price: number; tax_rate: number }>;

/** The complete lines of a published offer; an undeclared plan has none. */
export const offerLines = (
  model: ModelSummary | undefined,
): CommitmentSpec[] =>
  model?.offerPlan?.authority === "declared_model" ? model.offerPlan.lines : [];

/** The companies that earn a share of an offer: named by a line of its own, or by the rule that shares the price of its parts. */
export function offerPartners(model: ModelSummary): Set<string> {
  const relations = model.parameters?.relations;
  const shares = (Array.isArray(relations) ? relations : []).flatMap(
    (relation: { shares?: { partyId?: string }[] } | null) =>
      relation?.shares ?? [],
  );
  return new Set(
    [
      ...shares.map((share) => share.partyId),
      ...offerLines(model)
        .filter((line) => line.commitment === "split_settlement")
        .map((line) => line.resourceKey),
    ].filter((partner) => partner !== undefined),
  );
}

/** Whether a line belongs to a part of a composition. */
export const isIn = (line: CommitmentSpec, part: string) =>
  line.lineId.startsWith(`${part}:`);

/** The groups of parts of which the buyer takes one. */
export const offerChoices = (model: ModelSummary | undefined): string[][] =>
  offerLines(model).length ? (model?.offerPlan?.choices ?? []) : [];

/** The lines the shop adds by itself after the purchase. */
export const laterLines = (model: ModelSummary | undefined) =>
  offerLines(model).filter((line) =>
    model?.offerPlan?.later?.some((part) => isIn(line, part)),
  );

/** Every line somebody can buy: all but those the shop adds later. */
export const sellableLines = (model: ModelSummary | undefined) => {
  const later = laterLines(model);
  return offerLines(model).filter((line) => !later.includes(line));
};

/** What a purchase holds once these parts are taken: every line outside the choices and those of the taken parts. */
export function takenLines(
  model: ModelSummary | undefined,
  taken: ReadonlySet<string>,
): CommitmentSpec[] {
  const left = offerChoices(model)
    .flat()
    .filter((part) => !taken.has(part));
  return sellableLines(model).filter(
    (line) => !left.some((part) => isIn(line, part)),
  );
}

/** What a product costs in the other kind of purchase, where the shopper's two addresses make that another price: goods in one of which nothing travels, a download in one with a delivery. */
export type PriceElsewhere<Price> = {
  withoutDelivery?: Price;
  withDelivery?: Price;
};

/** The product at the price it has in a purchase with or without a delivery. */
export const pricedFor = <T extends PriceElsewhere<object>>(
  product: T,
  travels: boolean,
): T => ({
  ...product,
  ...(travels ? product.withDelivery : product.withoutDelivery),
});

/** Whether something travels in every purchase with these parts; the server decides it in the same way for a cart (`travels` in domain/travel.rs). A choice the shopper has not made can leave a purchase in which nothing does. `goods` says whether something in the open cart travels: an offer joins that cart, unless it has several parts and therefore an order of its own. */
export function purchaseTravels(
  model: ModelSummary | undefined,
  taken: ReadonlySet<string>,
  goods = false,
  productOf: (line: CommitmentSpec) => CatalogProductOption | undefined = () =>
    undefined,
) {
  if (goods && !model?.parameters?.composedOf) return true;
  const travels = (lines: CommitmentSpec[]) =>
    lines.some(
      (line) =>
        (line.commitment === "deliver" ||
          line.commitment === "loan_and_return") &&
        !model?.digitalLines?.includes(line.lineId) &&
        !productOf(line)?.extra?.digital,
    );
  const partTravels = (part: string) =>
    travels(sellableLines(model).filter((line) => isIn(line, part)));
  return (
    travels(takenLines(model, taken)) ||
    offerChoices(model).some(
      (group) =>
        !group.some((part) => taken.has(part)) && group.every(partTravels),
    )
  );
}

/** The product at the price it has in this offer. Of several purchases it can be part of, one in which nothing travels decides, as on the page of the offer before a choice is made. */
export function pricedInOffer<
  T extends CatalogProductOption & PriceElsewhere<object>,
>(model: ModelSummary, product: T, goods?: boolean): T {
  const sold = (line: CommitmentSpec) =>
    resolveLineProduct(model, line, [product], product.id);
  const parts = offerChoices(model).flat();
  const purchases = sellableLines(model)
    .filter(sold)
    .map((line) => new Set(parts.filter((part) => isIn(line, part))));
  // A page that does not know the number by which the offer names the product judges the offer as it opens.
  if (!purchases.length) purchases.push(new Set());
  return pricedFor(
    product,
    purchases.every((taken) => purchaseTravels(model, taken, goods, sold)),
  );
}

/** The commitments of an offer that no surface knows; such an offer is neither shown as another kind nor sold. */
export const unknownCommitments = (model: ModelSummary | undefined) => [
  ...new Set(
    offerLines(model)
      .map((line): string => line.commitment)
      .filter((kind) => !COMMITMENT_KINDS.some((known) => known === kind)),
  ),
];

/** The price product a composed model binds to a line. */
export function priceProduct(
  model: ModelSummary | undefined,
  line: CommitmentSpec,
) {
  const products = model?.parameters?.priceProducts as
    Record<string, unknown> | undefined;
  const id = products?.[line.lineId];
  return typeof id === "string" ? id : undefined;
}

/** Whether the shopper chooses the product of a line: only when the model names none. */
export const productIsChoice = (
  model: ModelSummary | undefined,
  line: CommitmentSpec,
) =>
  line.resourceType === "catalog_product" &&
  !line.resourceKey &&
  !priceProduct(model, line);

/** Source, kind and name of what a line other than goods is about, as the server names it. */
function ownSubject(model: ModelSummary, line: CommitmentSpec) {
  const orders = (resourceType: string, id: string) => ({
    source: "orders",
    resourceType,
    id: line.resourceKey ?? id,
  });
  switch (line.resourceType) {
    case "capacity_window":
      return {
        source: "inventory",
        resourceType: "window",
        id: lineResource(model, line),
      };
    case "entitlement":
      return orders("entitlement", `ent-${model.id}-${line.lineId}`);
    case "meter":
      return orders("meter", `meter-${model.id}`);
    case "service_milestone":
      return orders("service_milestone", line.lineId);
    case "agreement":
      return orders("agreement", `agr-${model.id}`);
    default:
      return orders("item", line.lineId);
  }
}

/**
 * The product that prices a line without leaving a choice, by ID or number: the one the offer binds, the
 * article a line of goods names, or the product that carries the name of what the line is about. A
 * composition binds every product it sells, except for goods.
 */
export function pricedBy(
  model: ModelSummary | undefined,
  line: CommitmentSpec,
): string | undefined {
  const bound = priceProduct(model, line);
  if (bound || !model) return bound;
  if (line.resourceType === "catalog_product") return line.resourceKey;
  return model.parameters?.composedOf ? undefined : ownSubject(model, line).id;
}

/**
 * The product a line sells. The product the offer names alone decides: when the shop has none under that
 * name there is none, so a different article is never sold in its place. Only a line of goods without a
 * product of its own leaves the choice to the shopper, starting with the first product.
 */
export function resolveLineProduct<T extends CatalogProductOption>(
  model: ModelSummary | undefined,
  line: CommitmentSpec,
  products: T[],
  chosen: string,
): T | undefined {
  const named = pricedBy(model, line);
  if (named)
    return products.find((p) => p.id === named || p.product_number === named);
  if (line.resourceType !== "catalog_product") return undefined;
  return chosen ? products.find((p) => p.id === chosen) : products[0];
}

/** Whether a line needs a time window. */
export const needsWindow = (line: CommitmentSpec) =>
  !!line.requiresSlot ||
  line.commitment === "reserve_window" ||
  line.commitment === "loan_and_return";

/** The resource of lines that name none themselves. */
const modelResource = (model: ModelSummary) =>
  typeof model.parameters?.resourceKey === "string"
    ? model.parameters.resourceKey
    : model.id;

/** The capacity pool a line books. */
export const lineResource = (model: ModelSummary, line: CommitmentSpec) =>
  line.resourceKey ?? modelResource(model);

/** Every capacity pool these lines of a model book, each once. */
export function bookableResources(
  model: ModelSummary | undefined,
  lines = offerLines(model),
): string[] {
  if (!model) return [];
  const keys = lines
    .filter(needsWindow)
    .map((line) => lineResource(model, line));
  if (keys.length) return [...new Set(keys)];
  return model.capabilities?.includes("inventory.reservations") ||
    model.parameters?.allocationMode === "time_window"
    ? [modelResource(model)]
    : [];
}

/** One time a purchase reserves, and the lines it stands for. */
export type BookedTime = { key: string; resource: string; lines: string[] };

/** The times these lines need: one for lines that share a booking, else one each. The first of a pool carries the name of the pool, so every place of a page that shows this pool means it. */
export function bookedTimes(
  model: ModelSummary | undefined,
  lines = offerLines(model),
): BookedTime[] {
  const times: BookedTime[] = [];
  const shared = model?.offerPlan?.sameBooking ?? [];
  for (const line of model ? lines.filter(needsWindow) : []) {
    const resource = lineResource(model!, line);
    const group = shared.find((lines) => lines.includes(line.lineId));
    const known = group && times.find((time) => group.includes(time.lines[0]));
    if (known) known.lines.push(line.lineId);
    else
      times.push({
        key: times.some((time) => time.resource === resource)
          ? `${resource}#${line.lineId}`
          : resource,
        resource,
        lines: [line.lineId],
      });
  }
  if (times.length) return times;
  return bookableResources(model, lines).map((resource) => ({
    key: resource,
    resource,
    lines: [],
  }));
}

/** The time between two values of a date field, named in the reader's language; none while one is missing or the end comes first. */
export function parseCustomTimeWindow(
  startValue: string,
  endValue: string,
  locale: string,
): DeclaredSlot | null {
  if (!startValue || !endValue) return null;
  const startMs = Date.parse(startValue);
  const endMs = Date.parse(endValue);
  if (
    !Number.isFinite(startMs) ||
    !Number.isFinite(endMs) ||
    endMs <= startMs
  ) {
    return null;
  }
  const startsAt = Math.floor(startMs / 1000);
  const endsAt = Math.floor(endMs / 1000);
  return {
    id: `custom-${startsAt}-${endsAt}`,
    label: windowText(locale, startsAt, endsAt),
    startsAt,
    endsAt,
  };
}

export function readSlots(model?: ModelSummary): DeclaredSlot[] {
  const raw = model?.parameters?.slots;
  if (!Array.isArray(raw)) return [];
  return raw.filter(
    (item): item is DeclaredSlot =>
      !!item &&
      typeof item === "object" &&
      typeof (item as DeclaredSlot).id === "string" &&
      typeof (item as DeclaredSlot).label === "string" &&
      typeof (item as DeclaredSlot).startsAt === "number" &&
      typeof (item as DeclaredSlot).endsAt === "number",
  );
}

/** The unit and allowance the published tariff of a line bills. */
const tariffTerms = (line: CommitmentSpec): MeteringTerms | null =>
  line.tariff?.unit
    ? { unit: line.tariff.unit, included: line.tariff.includedUnits ?? 0 }
    : null;

/** The usage terms a model states for lines without a tariff of their own. */
export function statedMetering(model?: ModelSummary): MeteringTerms | null {
  const raw = model?.parameters?.metering;
  const { unit, included } = (
    raw && typeof raw === "object" ? raw : {}
  ) as Partial<MeteringTerms>;
  return typeof unit === "string" && unit && typeof included === "number"
    ? { unit, included }
    : null;
}

/** The usage terms a model states, else those of its first line with a tariff. */
export const readMetering = (model?: ModelSummary): MeteringTerms | null =>
  statedMetering(model) ??
  offerLines(model).map(tariffTerms).find(Boolean) ??
  null;

/** Translates a backend-compiled `offerPlan` verbatim into cart `OfferLineRef` payloads without guessing missing terms. */
export function buildOfferCartItems(
  model: ModelSummary | undefined,
  tenant: string,
  productOf: (line: CommitmentSpec) => string | undefined,
  defaultSlot: DeclaredSlot | undefined,
  reservedAllocationId: string,
  metering: MeteringTerms | null,
  reservations?: ReadonlyMap<string, Booking>,
  /** The parts the buyer took where the offer leaves a choice. */
  taken: ReadonlySet<string> = new Set(),
): OfferBuildResult {
  const plan = model?.offerPlan;
  if (
    !model ||
    !plan ||
    plan.authority !== "declared_model" ||
    plan.lines.length === 0
  ) {
    return { items: [], blockedReason: "undeclaredOffer" };
  }
  if (unknownCommitments(model).length)
    return { items: [], blockedReason: "commitmentUnknown" };
  if (
    offerChoices(model).some(
      (group) => group.filter((part) => taken.has(part)).length !== 1,
    )
  )
    return { items: [], blockedReason: "choiceRequired" };
  const items: OfferCartItemPayload[] = [];
  for (const line of takenLines(model, taken)) {
    const needsCatalog = line.resourceType === "catalog_product";
    // An offer may name its product by number; the cart takes the ID of the product the page found.
    const sku = productOf(line) ?? priceProduct(model, line);
    if ((needsCatalog || model.parameters?.composedOf) && !sku) {
      return { items: [], blockedReason: "catalogProductRequired" };
    }
    const needsTerm = needsWindow(line);
    const reservation = reservations?.get(line.lineId);
    const activeSlot =
      reservations && needsTerm ? reservation?.slot : defaultSlot;
    if (needsTerm && !activeSlot) {
      return { items: [], blockedReason: "slotRequiredForCart" };
    }
    let charge: OfferCartItemPayload["offer"]["charge"];
    if (line.charge === "recurring") {
      if (
        !line.period ||
        (line.timing !== "advance" && line.timing !== "arrears")
      ) {
        return { items: [], blockedReason: "undeclaredOffer" };
      }
      charge = {
        kind: "recurring",
        period: line.period,
        timing: line.timing,
      };
    } else if (line.charge === "usage") {
      if (line.timing !== "advance" && line.timing !== "arrears") {
        return { items: [], blockedReason: "undeclaredOffer" };
      }
      const terms = tariffTerms(line) ?? metering;
      charge = {
        kind: "metered",
        unit: terms?.unit ?? line.resourceKey ?? "unit",
        included: terms?.included ?? 0,
        timing: line.timing,
      };
    } else if (line.charge === "milestone") {
      charge = { kind: "milestone", schedule: "acceptance" };
    } else {
      charge = { kind: "once" };
    }
    const commitment: OfferCartItemPayload["offer"]["commitment"] =
      line.commitment === "meter_usage"
        ? { kind: "process_usage" }
        : line.commitment === "provide_service" ||
            line.commitment === "split_settlement" ||
            line.commitment === "quote_agreement"
          ? { kind: "custom", code: line.commitment }
          : { kind: line.commitment };
    const held = reservation?.id ?? (reservations ? "" : reservedAllocationId);
    const own = ownSubject(model, line);
    const subject = needsCatalog
      ? { source: "catalog", resourceType: "product", id: sku ?? "" }
      : line.resourceType === "capacity_window" && held
        ? { ...own, id: `alloc:${held}` }
        : own;
    items.push({
      referencedId: sku ?? own.id,
      quantity: 1,
      offer: {
        lineId:
          activeSlot && !model.parameters?.composedOf
            ? `${line.lineId}-${activeSlot.id}`
            : line.lineId,
        offerId:
          model.offer?.id ??
          (model.parameters?.composedOf
            ? `offer:${model.id}@${plan.profileVersion}`
            : `offer:${model.id}`),
        offerVersion: model.offer?.version ?? 1,
        subject: { tenant, ...subject, version: "1" },
        commitment,
        charge,
        ...(needsTerm && activeSlot
          ? {
              term: {
                startEpochSecs: activeSlot.startsAt,
                endEpochSecs: activeSlot.endsAt,
              },
            }
          : {}),
      },
    });
  }
  return { items };
}
