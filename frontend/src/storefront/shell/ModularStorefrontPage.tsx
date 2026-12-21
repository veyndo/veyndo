/** Storefront modular business-model hub: loads live tenant models and consumes backend-compiled `offerPlan` commitments verbatim without frontend heuristics. */
import { useCallback, useEffect, useState } from "react";
import {
  capacitySlot,
  CommerceFlow,
  entitlementList,
  offerBundle,
  storefrontText,
  usageMeter,
} from "../../kit/storefront";
import { Button, Notice } from "../../kit/ui";
import { TrustedHostShell } from "../../shared/glass";
import { shopApi, type Cart } from "../../shared/api/shop-api";
import { useStorefront } from "./StorefrontContext";

export type CommitmentKindName =
  | "deliver"
  | "loan_and_return"
  | "reserve_window"
  | "grant_access"
  | "provide_service"
  | "meter_usage"
  | "split_settlement"
  | "quote_agreement";

export type CommitmentChargeName = "once" | "recurring" | "usage" | "milestone";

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

type EntitlementRow = {
  id: string;
  subjectId: string;
  state: "pending" | "active" | "suspended" | "revoked" | "expired";
  usedCount: number;
  maxUses?: number;
};

type CapacityAllocation = {
  id: string;
  startsAt: number;
  endsAt: number;
  quantity: number;
  state: string;
};

type MeteringParams = {
  periodKey: string;
  unit: string;
  consumed: number;
  included: number;
  ratedCharge: number;
};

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
    "undeclaredOffer" | "slotRequiredForCart" | "catalogProductRequired";
};

export type CatalogProductOption = {
  id: string;
  product_number?: string;
  name: string;
  price: number;
};

/** Selects the explicit shopper choice, else a product matching a declared `catalog_product` resourceKey, else the first catalog item. */
export function resolveCatalogProduct<T extends CatalogProductOption>(
  model: ModelSummary | undefined,
  products: T[],
  selectedProductId: string,
): T | undefined {
  if (products.length === 0) return undefined;
  if (selectedProductId) {
    const picked = products.find((p) => p.id === selectedProductId);
    if (picked) return picked;
  }
  const declaredKeys = (model?.offerPlan?.lines ?? [])
    .filter((l) => l.resourceType === "catalog_product" && l.resourceKey)
    .map((l) => l.resourceKey as string);
  for (const key of declaredKeys) {
    const matched = products.find(
      (p) => p.id === key || (p.product_number && p.product_number === key),
    );
    if (matched) return matched;
  }
  return products[0];
}

export function parseCustomTimeWindow(
  startValue: string,
  endValue: string,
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
    label: `${startValue} – ${endValue}`,
    startsAt,
    endsAt,
  };
}

function readSlots(model?: ModelSummary): DeclaredSlot[] {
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

function readMetering(model?: ModelSummary): MeteringParams | null {
  const raw = model?.parameters?.metering;
  if (!raw || typeof raw !== "object") return null;
  const m = raw as Partial<MeteringParams>;
  if (
    typeof m.periodKey === "string" &&
    typeof m.unit === "string" &&
    typeof m.consumed === "number" &&
    typeof m.included === "number" &&
    typeof m.ratedCharge === "number"
  ) {
    return m as MeteringParams;
  }
  return null;
}

function buildSubjectRef(
  line: CommitmentSpec,
  modelId: string,
  tenant: string,
  primaryProductId: string | undefined,
  reservedAllocationId: string,
  resourceKey: string,
  metering: MeteringParams | null,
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
          : (line.resourceKey ?? resourceKey),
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
        id: line.resourceKey ?? metering?.periodKey ?? `meter-${modelId}`,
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

function priceProduct(model: ModelSummary | undefined, line: CommitmentSpec) {
  const products = model?.parameters?.priceProducts as
    Record<string, unknown> | undefined;
  const id = products?.[line.lineId];
  return typeof id === "string" ? id : undefined;
}

/** Translates a backend-compiled `offerPlan` verbatim into cart `OfferLineRef` payloads without guessing missing terms. */
export function buildOfferCartItems(
  model: ModelSummary | undefined,
  tenant: string,
  primaryProductId: string | undefined,
  defaultSlot: DeclaredSlot | undefined,
  reservedAllocationId: string,
  metering: MeteringParams | null,
  reservations?: ReadonlyMap<string, { slot: DeclaredSlot; id: string }>,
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
  const fallbackResourceKey =
    typeof model.parameters?.resourceKey === "string"
      ? model.parameters.resourceKey
      : model.id;
  const items: OfferCartItemPayload[] = [];
  for (const line of plan.lines) {
    const needsCatalog = line.resourceType === "catalog_product";
    const bound = priceProduct(model, line);
    const sku = bound ?? (needsCatalog ? primaryProductId : undefined);
    if ((needsCatalog || model.parameters?.composedOf) && !sku) {
      return { items: [], blockedReason: "catalogProductRequired" };
    }
    const needsTerm =
      line.requiresSlot ||
      line.commitment === "reserve_window" ||
      line.commitment === "loan_and_return";
    const reservation = reservations?.get(
      line.resourceKey ?? fallbackResourceKey,
    );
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
      charge = {
        kind: "metered",
        unit: metering?.unit ?? line.resourceKey ?? "unit",
        included: metering?.included ?? 0,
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
      fallbackResourceKey,
      metering,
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

export default function ModularStorefrontPage({
  initialProfile,
  locale,
}: {
  initialProfile: string;
  locale: string;
}) {
  const { shopTenant, products, openBag, cart, save } = useStorefront();
  const t = storefrontText(locale);
  const [models, setModels] = useState<ModelSummary[]>([]);
  const [profile, setProfile] = useState(initialProfile);
  const [selectedSlot, setSelectedSlot] = useState("");
  const [selectedProductId, setSelectedProductId] = useState("");
  const [customStart, setCustomStart] = useState("");
  const [customEnd, setCustomEnd] = useState("");
  const [reservedAllocationId, setReservedAllocationId] = useState("");
  const [poolTotal, setPoolTotal] = useState(0);
  const [allocations, setAllocations] = useState<CapacityAllocation[]>([]);
  const [entitlements, setEntitlements] = useState<EntitlementRow[]>([]);
  const [statusNote, setStatusNote] = useState("");
  const [busy, setBusy] = useState(false);

  const [pickedResource, setPickedResource] = useState("");
  const [bookings, setBookings] = useState(
    new Map<string, { slot: DeclaredSlot; id: string }>(),
  );
  const activeModel = models.find((m) => m.id === profile);
  const activeProfileId = activeModel?.id ?? profile;
  const activeCaps = new Set(activeModel?.capabilities ?? []);
  const activeOfferPlan = activeModel?.offerPlan ?? null;
  const offerLines =
    activeOfferPlan?.authority === "declared_model"
      ? activeOfferPlan.lines
      : [];
  const hasCapacity =
    activeCaps.has("inventory.reservations") ||
    activeModel?.parameters?.allocationMode === "time_window" ||
    offerLines.some(
      (l) =>
        l.requiresSlot ||
        l.commitment === "reserve_window" ||
        l.commitment === "loan_and_return",
    );
  const declaredSlots = readSlots(activeModel);
  const customSlot = parseCustomTimeWindow(customStart, customEnd);
  const activeSlot =
    declaredSlots.length > 0
      ? (declaredSlots.find((s) => s.id === selectedSlot) ?? declaredSlots[0])
      : (customSlot ?? undefined);
  const fallbackKey =
    typeof activeModel?.parameters?.resourceKey === "string"
      ? activeModel.parameters.resourceKey
      : activeProfileId;
  const resources = [
    ...new Set(
      offerLines
        .filter(
          (l) =>
            l.requiresSlot ||
            l.commitment === "reserve_window" ||
            l.commitment === "loan_and_return",
        )
        .map((l) => l.resourceKey ?? fallbackKey),
    ),
  ];
  const resourceKey = resources.includes(pickedResource)
    ? pickedResource
    : (resources[0] ?? fallbackKey);
  const bookingScope = JSON.stringify([
    shopTenant,
    profile,
    activeOfferPlan?.profileVersion,
  ]);
  const reservations = new Map(
    resources.flatMap((key) => {
      const booking = bookings.get(JSON.stringify([bookingScope, key]));
      return booking ? [[key, booking] as const] : [];
    }),
  );
  const metering = readMetering(activeModel);

  const loadCapacity = useCallback(async () => {
    if (!hasCapacity || !resourceKey) {
      setAllocations([]);
      setPoolTotal(0);
      return;
    }
    try {
      const res = await fetch(
        `/store-api/commerce/capacity/${encodeURIComponent(resourceKey)}`,
        { headers: { "x-tenant": shopTenant } },
      );
      if (!res.ok) return;
      const data = (await res.json()) as {
        pool?: { totalCapacity: number } | null;
        allocations?: CapacityAllocation[];
      };
      setPoolTotal(data.pool?.totalCapacity ?? 0);
      setAllocations(data.allocations ?? []);
    } catch {
      /* retain last loaded pool view */
    }
  }, [hasCapacity, resourceKey, shopTenant]);

  useEffect(() => {
    if (initialProfile) setProfile(initialProfile);
  }, [initialProfile]);

  useEffect(() => {
    const controller = new AbortController();
    setModels([]);
    fetch("/store-api/commerce/models", {
      signal: controller.signal,
      headers: { "x-tenant": shopTenant },
    })
      .then((res) => (res.ok ? res.json() : null))
      .then((data: { models?: ModelSummary[] } | null) => {
        const list = Array.isArray(data?.models) ? data.models : [];
        if (controller.signal.aborted) return;
        setModels(list);
        if (list.length > 0) {
          setProfile(
            (current) => current || (list.length === 1 ? list[0].id : ""),
          );
        }
      })
      .catch(() => {
        if (!controller.signal.aborted) setModels([]);
      });
    return () => controller.abort();
  }, [shopTenant]);

  useEffect(() => {
    void loadCapacity();
  }, [loadCapacity]);

  useEffect(() => {
    if (!cart?.id) {
      setEntitlements([]);
      return;
    }
    fetch(`/store-api/commerce/entitlements/${encodeURIComponent(cart.id)}`, {
      headers: { "x-tenant": shopTenant },
    })
      .then((res) => (res.ok ? res.json() : { entitlements: [] }))
      .then((data: { entitlements?: EntitlementRow[] }) =>
        setEntitlements(data.entitlements ?? []),
      )
      .catch(() => setEntitlements([]));
  }, [shopTenant, cart?.id]);

  const slotRemaining = (startsAt: number, endsAt: number) => {
    const used = allocations
      .filter(
        (a) =>
          a.state !== "released" && a.startsAt < endsAt && a.endsAt > startsAt,
      )
      .reduce((acc, a) => acc + a.quantity, 0);
    return Math.max(0, poolTotal - used);
  };

  const primaryProduct = resolveCatalogProduct(
    activeModel,
    products,
    selectedProductId,
  );
  const OfferPart = offerBundle.Component;
  const SlotPart = capacitySlot.Component;
  const EntPart = entitlementList.Component;
  const MeterPart = usageMeter.Component;
  const currency = cart?.price.currency ?? "EUR";

  async function reserveWindow(slotId: string) {
    const slot =
      slotId === "custom"
        ? customSlot
        : (declaredSlots.find((s) => s.id === slotId) ?? declaredSlots[0]);
    if (!slot || !resourceKey) {
      if (slotId === "custom") setStatusNote(t("customSlotInvalid"));
      return;
    }
    setBusy(true);
    try {
      const res = await fetch("/store-api/commerce/capacity/reserve", {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          "x-tenant": shopTenant,
        },
        body: JSON.stringify({
          resourceKey,
          startsAt: slot.startsAt,
          endsAt: slot.endsAt,
          quantity: 1,
        }),
      });
      if (!res.ok) {
        setStatusNote(t("slotReserveFailed", { slot: slot.label }));
        return;
      }
      const alloc = (await res.json()) as { id: string };
      setSelectedSlot(slot.id);
      setReservedAllocationId(alloc.id);
      setBookings((previous) =>
        new Map(previous).set(JSON.stringify([bookingScope, resourceKey]), {
          slot,
          id: alloc.id,
        }),
      );
      setStatusNote(
        t("slotReservedStatus", { slot: slot.label, id: alloc.id }),
      );
      await loadCapacity();
    } catch {
      setStatusNote(t("slotReserveFailed", { slot: slot.label }));
    } finally {
      setBusy(false);
    }
  }

  const pricedProduct = (line: CommitmentSpec) => {
    const id = priceProduct(activeModel, line);
    return id
      ? products.find((p) => p.id === id)
      : line.resourceType === "catalog_product"
        ? primaryProduct
        : undefined;
  };
  const needsProductChoice = offerLines.some(
    (line) =>
      line.resourceType === "catalog_product" &&
      !priceProduct(activeModel, line),
  );
  const missingPrices =
    !!activeModel?.parameters?.composedOf &&
    offerLines.some((line) => !pricedProduct(line));
  async function addOfferToCart() {
    const built = buildOfferCartItems(
      activeModel,
      shopTenant,
      primaryProduct?.id,
      activeSlot,
      reservedAllocationId,
      metering,
      resources.length > 1 || activeModel?.parameters?.composedOf
        ? reservations
        : undefined,
    );
    if (built.items.length === 0) {
      setStatusNote(t(built.blockedReason ?? "undeclaredOffer"));
      return;
    }
    setBusy(true);
    try {
      const current =
        cart ??
        (await shopApi<Cart>("/store-api/checkout/cart", {
          session: localStorage.getItem("rac-session") || "storefront",
        }));
      const nextCart = await shopApi<Cart>(
        "/store-api/checkout/cart/line-item",
        { items: built.items },
        current.token,
      );
      save(nextCart);
      setStatusNote(
        t("bundleAddedStatus", {
          count: built.items.length,
          slot: activeSlot?.label ?? activeModel?.id ?? activeProfileId,
        }),
      );
      openBag();
    } finally {
      setBusy(false);
    }
  }

  return (
    <main className="shop-content" aria-label={t("businessModels")}>
      <section className="panel" aria-label={t("businessModels")}>
        <div className="vy-sf-flow-head">
          <h1>{t("businessModels")}</h1>
          <div className="vy-sf-flow-actions">
            {models.map((item) => (
              <Button
                key={item.id}
                type="button"
                tone={activeProfileId === item.id ? "primary" : "secondary"}
                onClick={() => {
                  setProfile(item.id);
                  setSelectedSlot("");
                  setSelectedProductId("");
                  setReservedAllocationId("");
                  location.hash = `#commerce-flow/${encodeURIComponent(item.id)}`;
                }}
              >
                {item.title || item.id}
              </Button>
            ))}
          </div>
        </div>
        {statusNote && <Notice tone="neutral">{statusNote}</Notice>}
      </section>

      {activeModel && offerLines.length === 0 && (
        <Notice tone="neutral">{t("undeclaredOffer")}</Notice>
      )}

      {activeModel && offerLines.length > 0 && (
        <>
          {needsProductChoice && products.length > 1 && (
            <label className="vy-sf-flow-picker">
              <span>{t("catalogProductSelect")}</span>
              <select
                value={primaryProduct?.id ?? ""}
                onChange={(e) => setSelectedProductId(e.target.value)}
              >
                {products.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.product_number
                      ? `${p.name} (${p.product_number})`
                      : p.name}
                  </option>
                ))}
              </select>
            </label>
          )}
          {missingPrices ? (
            <Notice tone="neutral">{t("catalogProductRequired")}</Notice>
          ) : (
            <OfferPart
              locale={locale}
              bundleId={
                needsProductChoice && primaryProduct
                  ? primaryProduct.id
                  : activeModel.id
              }
              title={
                needsProductChoice && primaryProduct
                  ? primaryProduct.name
                  : activeModel.title
              }
              currency={currency}
              totalPrice={offerLines.reduce(
                (sum, line) => sum + (pricedProduct(line)?.price ?? 0),
                0,
              )}
              lines={offerLines.map((line) => ({
                id: line.lineId,
                label:
                  line.resourceType === "capacity_window" && activeSlot
                    ? `${t("reserveSlot")} (${activeSlot.label})`
                    : line.resourceType === "entitlement"
                      ? t("digitalKind")
                      : line.resourceType === "meter"
                        ? t("usageMeter")
                        : line.resourceType === "service_milestone"
                          ? t("serviceKind")
                          : line.resourceType === "agreement"
                            ? t("quoteKind")
                            : line.resourceType === "catalog_product"
                              ? (pricedProduct(line)?.name ?? t("physicalKind"))
                              : (line.resourceKey ?? line.lineId),
                commitment: line.commitment,
                charge: line.charge,
                price: pricedProduct(line)?.price ?? 0,
                currency,
              }))}
              onAddToCart={() => {
                if (!busy) void addOfferToCart();
              }}
            />
          )}
        </>
      )}

      {resources.length > 1 && (
        <section aria-label={t("reserveSlot")}>
          {resources.map((key) => (
            <Button
              type="button"
              key={key}
              disabled={busy}
              tone={resourceKey === key ? "primary" : "secondary"}
              onClick={() => {
                setPickedResource(key);
                setSelectedSlot(reservations.get(key)?.slot.id ?? "");
                setCustomStart("");
                setCustomEnd("");
              }}
            >
              {key} {reservations.get(key)?.slot.label}
            </Button>
          ))}
        </section>
      )}
      {hasCapacity && declaredSlots.length > 0 && (
        <SlotPart
          locale={locale}
          resourceKey={resourceKey}
          title={t("reserveSlot")}
          slots={declaredSlots.map((slot) => ({
            id: slot.id,
            label: slot.label,
            remaining: slotRemaining(slot.startsAt, slot.endsAt),
            total: poolTotal,
            selected: (activeSlot?.id ?? "") === slot.id,
          }))}
          onSelect={({ value }) => {
            if (!busy) void reserveWindow(value);
          }}
        />
      )}

      {hasCapacity && declaredSlots.length === 0 && (
        <section aria-label={t("reserveSlot")} className="modular-custom-slot">
          <h3>{t("reserveSlot")}</h3>
          <div className="modular-custom-slot-fields">
            <label>
              <span>{t("customSlotStart")}</span>
              <input
                type="datetime-local"
                value={customStart}
                onChange={(e) => setCustomStart(e.target.value)}
              />
            </label>
            <label>
              <span>{t("customSlotEnd")}</span>
              <input
                type="datetime-local"
                value={customEnd}
                onChange={(e) => setCustomEnd(e.target.value)}
              />
            </label>
            <button
              type="button"
              disabled={busy}
              onClick={() => {
                if (!busy) void reserveWindow("custom");
              }}
            >
              {t("customSlotReserve")}
            </button>
          </div>
        </section>
      )}

      {entitlements.length > 0 && (
        <EntPart
          locale={locale}
          holderLabel={shopTenant}
          entitlements={entitlements.map((e) => ({
            id: e.id,
            subjectLabel: e.subjectId,
            state: e.state,
            usedCount: e.usedCount,
            maxUses: e.maxUses,
          }))}
        />
      )}

      {metering && (
        <MeterPart
          locale={locale}
          title={t("usageMeter")}
          periodKey={metering.periodKey}
          unit={metering.unit}
          consumed={metering.consumed}
          included={metering.included}
          ratedCharge={metering.ratedCharge}
          currency={currency}
        />
      )}

      {activeProfileId && (
        <CommerceFlow
          profileId={activeProfileId}
          tenant={shopTenant}
          locale={locale}
          onSelectAction={async (_task, action) => {
            if (
              action.operation === "commerce.capacity.reserve" &&
              activeSlot
            ) {
              await reserveWindow(activeSlot.id);
              return;
            }
            if (
              action.operation === "checkout.complete" ||
              action.operation === "cart.offer"
            ) {
              await addOfferToCart();
              return;
            }
            setStatusNote(
              t("actionExecutedStatus", {
                op: action.operation,
                state: "ready",
              }),
            );
          }}
        />
      )}

      <TrustedHostShell
        request={async (path, body, method) => {
          const res = await fetch(path, {
            method: method ?? (body === undefined ? "GET" : "POST"),
            headers: {
              "Content-Type": "application/json",
              "x-tenant": shopTenant,
            },
            body: body === undefined ? undefined : JSON.stringify(body),
          });
          if (!res.ok) throw new Error(await res.text());
          return res.json();
        }}
        tenant={shopTenant}
        mode="storefront"
        surface={
          new URLSearchParams(location.search).get("glassSurface") === "embed"
            ? "embed"
            : "storefront"
        }
      />
    </main>
  );
}
