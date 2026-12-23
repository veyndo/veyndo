/** Compiled offers as every storefront surface reads them: line products, capacity windows, usage terms and exact cart payloads, without filling in a missing term or product. */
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
};

export type ModelSummary = {
  id: string;
  version?: string;
  title: string;
  source: string;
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
    | "catalogProductRequired";
};

export type CatalogProductOption = {
  id: string;
  product_number?: string;
  name: string;
  price: number;
  /** Percent of tax the price of a shopper without an account contains. */
  tax_rate?: number;
};

/** The complete lines of a published offer; an undeclared plan has none. */
export const offerLines = (
  model: ModelSummary | undefined,
): CommitmentSpec[] =>
  model?.offerPlan?.authority === "declared_model" ? model.offerPlan.lines : [];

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

/**
 * The product a line sells. A bound price product or a declared `resourceKey` alone decides: when no
 * product carries it there is none, so a different article is never sold in its place. Only a line
 * without either leaves the choice to the shopper, starting with the first product.
 */
export function resolveLineProduct<T extends CatalogProductOption>(
  model: ModelSummary | undefined,
  line: CommitmentSpec,
  products: T[],
  chosen: string,
): T | undefined {
  const bound = priceProduct(model, line);
  if (bound) return products.find((p) => p.id === bound);
  if (line.resourceType !== "catalog_product") return undefined;
  if (line.resourceKey)
    return products.find(
      (p) => p.id === line.resourceKey || p.product_number === line.resourceKey,
    );
  return chosen ? products.find((p) => p.id === chosen) : products[0];
}

/** Whether a line is sold only with a catalogue product: checkout refuses a composed offer that leaves one out. */
export const needsProduct = (
  model: ModelSummary | undefined,
  line: CommitmentSpec,
) =>
  !!model?.parameters?.composedOf ||
  line.resourceType === "catalog_product" ||
  !!priceProduct(model, line);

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

/** Every capacity pool a model books, each once. */
export function bookableResources(model: ModelSummary | undefined): string[] {
  if (!model) return [];
  const keys = offerLines(model)
    .filter(needsWindow)
    .map((line) => lineResource(model, line));
  if (keys.length) return [...new Set(keys)];
  return model.capabilities?.includes("inventory.reservations") ||
    model.parameters?.allocationMode === "time_window"
    ? [modelResource(model)]
    : [];
}

export function parseCustomTimeWindow(
  startValue: string,
  endValue: string,
  locale?: string,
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
    label: new Intl.DateTimeFormat(locale, {
      dateStyle: "medium",
      timeStyle: "short",
    }).formatRange(startMs, endMs),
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

function buildSubjectRef(
  line: CommitmentSpec,
  modelId: string,
  tenant: string,
  primaryProductId: string | undefined,
  reservedAllocationId: string,
  resourceKey: string,
) {
  switch (line.resourceType) {
    case "catalog_product":
      return {
        tenant,
        source: "catalog",
        resourceType: "product",
        id: primaryProductId ?? "",
        version: "1",
      };
    case "capacity_window":
      return {
        tenant,
        source: "inventory",
        resourceType: "window",
        id: reservedAllocationId
          ? `alloc:${reservedAllocationId}`
          : resourceKey,
        version: "1",
      };
    case "entitlement":
      return {
        tenant,
        source: "orders",
        resourceType: "entitlement",
        id: line.resourceKey ?? `ent-${modelId}-${line.lineId}`,
        version: "1",
      };
    case "meter":
      return {
        tenant,
        source: "orders",
        resourceType: "meter",
        id: line.resourceKey ?? `meter-${modelId}`,
        version: "1",
      };
    case "service_milestone":
      return {
        tenant,
        source: "orders",
        resourceType: "service_milestone",
        id: line.resourceKey ?? line.lineId,
        version: "1",
      };
    case "agreement":
      return {
        tenant,
        source: "orders",
        resourceType: "agreement",
        id: line.resourceKey ?? `agr-${modelId}`,
        version: "1",
      };
    default:
      return {
        tenant,
        source: "orders",
        resourceType: "item",
        id: line.resourceKey ?? line.lineId,
        version: "1",
      };
  }
}

/** Translates a backend-compiled `offerPlan` verbatim into cart `OfferLineRef` payloads without guessing missing terms. */
export function buildOfferCartItems(
  model: ModelSummary | undefined,
  tenant: string,
  productOf: (line: CommitmentSpec) => string | undefined,
  defaultSlot: DeclaredSlot | undefined,
  reservedAllocationId: string,
  metering: MeteringTerms | null,
  reservations?: ReadonlyMap<string, Booking>,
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
  const items: OfferCartItemPayload[] = [];
  for (const line of plan.lines) {
    const needsCatalog = line.resourceType === "catalog_product";
    const sku =
      priceProduct(model, line) ?? (needsCatalog ? productOf(line) : undefined);
    if ((needsCatalog || model.parameters?.composedOf) && !sku) {
      return { items: [], blockedReason: "catalogProductRequired" };
    }
    const needsTerm = needsWindow(line);
    const reservation = reservations?.get(lineResource(model, line));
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
    const subject = buildSubjectRef(
      line,
      model.id,
      tenant,
      sku,
      reservation?.id ?? (reservations ? "" : reservedAllocationId),
      lineResource(model, line),
    );
    items.push({
      referencedId: sku ?? line.resourceKey ?? subject.id,
      quantity: 1,
      offer: {
        lineId:
          activeSlot && !model.parameters?.composedOf
            ? `${line.lineId}-${activeSlot.id}`
            : line.lineId,
        offerId: model.parameters?.composedOf
          ? "offer:" + model.id + "@" + plan.profileVersion
          : model.id,
        offerVersion: 1,
        subject,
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
