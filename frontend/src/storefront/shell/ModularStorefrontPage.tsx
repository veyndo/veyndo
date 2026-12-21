/** Storefront modular business-model hub: loads live tenant models, derives commitments/widgets strictly from declared capabilities and parameters, and submits real offers to cart. */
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

export type ModelSummary = {
  id: string;
  title: string;
  source: string;
  capabilities?: string[];
  parameters?: Record<string, unknown>;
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

export type DerivedCommitmentLine = {
  id: string;
  kind: "primary" | "capacity" | "entitlement";
  commitment: "deliver" | "loan_and_return" | "reserve_window" | "grant_access";
  charge: "once" | "recurring";
};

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

/** Purely derives offer lines from declared capabilities and parameters without matching profile names. */
export function deriveOfferCommitments(
  model: ModelSummary | undefined,
  hasSelectedSlot: boolean,
): DerivedCommitmentLine[] {
  if (!model) return [];
  const caps = new Set(model.capabilities ?? []);
  const params = model.parameters ?? {};
  const fulfilmentMode =
    typeof params.fulfilmentMode === "string" ? params.fulfilmentMode : "";
  const isRental = fulfilmentMode === "loan_and_return";
  const hasCapacity =
    caps.has("inventory.reservations") ||
    params.allocationMode === "time_window";
  const hasShipping = caps.has("shipping.delivery");
  const hasEntitlement =
    typeof params.entitlementScope === "string" ||
    typeof params.billingCycle === "string" ||
    (caps.has("orders.fulfilment") && !hasShipping && !hasCapacity);
  const hasPrimary =
    isRental ||
    hasShipping ||
    caps.has("catalog.resources") ||
    (caps.has("orders.fulfilment") && !hasEntitlement);

  const lines: DerivedCommitmentLine[] = [];
  if (hasPrimary) {
    lines.push({
      id: `line-primary-${model.id}`,
      kind: "primary",
      commitment: isRental ? "loan_and_return" : "deliver",
      charge: "once",
    });
  }
  if (hasCapacity && hasSelectedSlot) {
    lines.push({
      id: `line-cap-${model.id}`,
      kind: "capacity",
      commitment: "reserve_window",
      charge: "once",
    });
  }
  if (hasEntitlement) {
    lines.push({
      id: `line-ent-${model.id}`,
      kind: "entitlement",
      commitment: "grant_access",
      charge: "recurring",
    });
  }
  return lines;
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
  const [reservedAllocationId, setReservedAllocationId] = useState("");
  const [poolTotal, setPoolTotal] = useState(0);
  const [allocations, setAllocations] = useState<CapacityAllocation[]>([]);
  const [entitlements, setEntitlements] = useState<EntitlementRow[]>([]);
  const [statusNote, setStatusNote] = useState("");
  const [busy, setBusy] = useState(false);

  const activeModel = models.find((m) => m.id === profile) ?? models[0];
  const activeProfileId = activeModel?.id ?? profile;
  const activeCaps = new Set(activeModel?.capabilities ?? []);
  const hasCapacity =
    activeCaps.has("inventory.reservations") ||
    activeModel?.parameters?.allocationMode === "time_window";
  const declaredSlots = readSlots(activeModel);
  const activeSlot =
    declaredSlots.find((s) => s.id === selectedSlot) ?? declaredSlots[0];
  const resourceKey =
    typeof activeModel?.parameters?.resourceKey === "string"
      ? activeModel.parameters.resourceKey
      : activeProfileId;
  const metering = readMetering(activeModel);
  const commitmentLines = deriveOfferCommitments(activeModel, !!activeSlot);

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
    fetch("/store-api/commerce/models", { headers: { "x-tenant": shopTenant } })
      .then((res) => (res.ok ? res.json() : null))
      .then((data: { models?: ModelSummary[] } | null) => {
        const list = Array.isArray(data?.models) ? data.models : [];
        setModels(list);
        if (list.length > 0) {
          setProfile((current) =>
            list.some((m) => m.id === current) ? current : list[0].id,
          );
        }
      })
      .catch(() => setModels([]));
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

  const primaryProduct = products[0];
  const OfferPart = offerBundle.Component;
  const SlotPart = capacitySlot.Component;
  const EntPart = entitlementList.Component;
  const MeterPart = usageMeter.Component;
  const currency = cart?.price.currency ?? "EUR";

  async function reserveWindow(slotId: string) {
    const slot = declaredSlots.find((s) => s.id === slotId) ?? declaredSlots[0];
    if (!slot || !resourceKey) return;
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

  async function addDerivedOfferToCart() {
    if (!primaryProduct || !activeModel || commitmentLines.length === 0) return;
    setBusy(true);
    try {
      const current =
        cart ??
        (await shopApi<Cart>("/store-api/checkout/cart", {
          session: localStorage.getItem("rac-session") || "storefront",
        }));
      const items = commitmentLines.map((line) => {
        if (line.kind === "capacity" && activeSlot) {
          return {
            referencedId: primaryProduct.id,
            quantity: 1,
            offer: {
              lineId: `${line.id}-${activeSlot.id}`,
              offerId: activeModel.id,
              offerVersion: 1,
              subject: {
                tenant: shopTenant,
                source: "inventory",
                resourceType: "window",
                id: reservedAllocationId
                  ? `alloc:${reservedAllocationId}`
                  : resourceKey,
                version: "1",
              },
              commitment: { kind: line.commitment },
              charge: { kind: line.charge },
              term: {
                startEpochSecs: activeSlot.startsAt,
                endEpochSecs: activeSlot.endsAt,
              },
            },
          };
        }
        if (line.kind === "entitlement") {
          return {
            referencedId: primaryProduct.id,
            quantity: 1,
            offer: {
              lineId: line.id,
              offerId: activeModel.id,
              offerVersion: 1,
              subject: {
                tenant: shopTenant,
                source: "orders",
                resourceType: "entitlement",
                id: `ent-${activeModel.id}`,
                version: "1",
              },
              commitment: { kind: line.commitment },
              charge: { kind: "recurring", period: "month", timing: "advance" },
            },
          };
        }
        return {
          referencedId: primaryProduct.id,
          quantity: 1,
          offer: {
            lineId: line.id,
            offerId: activeModel.id,
            offerVersion: 1,
            subject: {
              tenant: shopTenant,
              source: "catalog",
              resourceType: "product",
              id: primaryProduct.id,
              version: "1",
            },
            commitment: { kind: line.commitment },
            charge: { kind: line.charge },
            ...(line.commitment === "loan_and_return" && activeSlot
              ? {
                  term: {
                    startEpochSecs: activeSlot.startsAt,
                    endEpochSecs: activeSlot.endsAt,
                  },
                }
              : {}),
          },
        };
      });
      const nextCart = await shopApi<Cart>(
        "/store-api/checkout/cart/line-item",
        { items },
        current.token,
      );
      save(nextCart);
      setStatusNote(
        t("bundleAddedStatus", {
          count: items.length,
          slot: activeSlot?.label ?? activeModel.id,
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

      {activeModel && commitmentLines.length > 0 && (
        <OfferPart
          locale={locale}
          bundleId={primaryProduct?.id ?? activeModel.id}
          title={primaryProduct?.name ?? activeModel.title}
          currency={currency}
          totalPrice={primaryProduct?.price ?? 0}
          lines={commitmentLines.map((line) => ({
            id: line.id,
            label:
              line.kind === "capacity" && activeSlot
                ? `${t("reserveSlot")} (${activeSlot.label})`
                : line.kind === "entitlement"
                  ? t("digitalKind")
                  : (primaryProduct?.name ?? t("physicalKind")),
            commitment: line.commitment,
            charge: line.charge,
            price: line.kind === "primary" ? (primaryProduct?.price ?? 0) : 0,
            currency,
          }))}
          onAddToCart={() => {
            if (!busy) void addDerivedOfferToCart();
          }}
        />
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
              await addDerivedOfferToCart();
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
