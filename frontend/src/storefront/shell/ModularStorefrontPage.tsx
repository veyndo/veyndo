/** Storefront modular business-model hub: dynamically loads tenant/custom models, live PostgreSQL capacity slots, entitlements and submits real multi-commitment offers to cart. */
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

type ModelSummary = {
  id: string;
  title: string;
  source: string;
  capabilities?: string[];
  parameters?: Record<string, unknown>;
};

const FALLBACK_PROFILES: ModelSummary[] = [
  {
    id: "combined-messdienst",
    title: "combined-messdienst",
    source: "builtin",
    parameters: { fulfilmentMode: "loan_and_return" },
  },
  { id: "physical-goods", title: "physical-goods", source: "builtin" },
  { id: "digital-access", title: "digital-access", source: "builtin" },
  {
    id: "rental",
    title: "rental",
    source: "builtin",
    parameters: { fulfilmentMode: "loan_and_return" },
  },
  { id: "subscription", title: "subscription", source: "builtin" },
  { id: "usage-billing", title: "usage-billing", source: "builtin" },
  { id: "booking-capacity", title: "booking-capacity", source: "builtin" },
  { id: "marketplace", title: "marketplace", source: "builtin" },
];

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

const SLOTS = [
  { id: "slot-0900", label: "09:00 - 11:00", startsAt: 9000, endsAt: 9720 },
  { id: "slot-1300", label: "13:00 - 15:00", startsAt: 13000, endsAt: 13720 },
] as const;

export default function ModularStorefrontPage({
  initialProfile,
  locale,
}: {
  initialProfile: string;
  locale: string;
}) {
  const { shopTenant, products, openBag, cart, save } = useStorefront();
  const t = storefrontText(locale);
  const [models, setModels] = useState<ModelSummary[]>(FALLBACK_PROFILES);
  const [profile, setProfile] = useState(
    initialProfile || "combined-messdienst",
  );
  const [selectedSlot, setSelectedSlot] = useState<string>("slot-0900");
  const [resourceKey, setResourceKey] = useState<string>("nordmess-montage");
  const [reservedAllocationId, setReservedAllocationId] = useState<string>("");
  const [poolTotal, setPoolTotal] = useState<number>(4);
  const [allocations, setAllocations] = useState<CapacityAllocation[]>([]);
  const [entitlements, setEntitlements] = useState<EntitlementRow[]>([]);
  const [statusNote, setStatusNote] = useState("");
  const [busy, setBusy] = useState(false);

  const loadCapacity = useCallback(async () => {
    try {
      const res = await fetch("/store-api/commerce/capacity/nordmess-montage", {
        headers: { "x-tenant": shopTenant },
      });
      if (!res.ok) return;
      const data = (await res.json()) as {
        resourceKey?: string;
        pool?: { totalCapacity: number } | null;
        allocations?: CapacityAllocation[];
      };
      if (data.resourceKey) setResourceKey(data.resourceKey);
      if (data.pool?.totalCapacity) setPoolTotal(data.pool.totalCapacity);
      setAllocations(data.allocations ?? []);
    } catch {
      /* retain last loaded pool view */
    }
  }, [shopTenant]);

  useEffect(() => {
    if (initialProfile) setProfile(initialProfile);
  }, [initialProfile]);

  useEffect(() => {
    fetch("/store-api/commerce/models", { headers: { "x-tenant": shopTenant } })
      .then((res) => (res.ok ? res.json() : null))
      .then((data: { models?: ModelSummary[] } | null) => {
        if (data?.models?.length) {
          setModels(data.models);
        }
      })
      .catch(() => {});
    void loadCapacity();
  }, [shopTenant, loadCapacity]);

  useEffect(() => {
    fetch(
      `/store-api/commerce/entitlements/${encodeURIComponent(cart?.id || "nordmess-holder")}`,
      {
        headers: { "x-tenant": shopTenant },
      },
    )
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

  const activeSlot = SLOTS.find((s) => s.id === selectedSlot) ?? SLOTS[0];
  const activeModel = models.find((m) => m.id === profile);
  const includeRental =
    activeModel?.parameters?.fulfilmentMode === "loan_and_return";
  const primaryProduct = products[0];
  const OfferPart = offerBundle.Component;
  const SlotPart = capacitySlot.Component;
  const EntPart = entitlementList.Component;
  const MeterPart = usageMeter.Component;
  const currency = cart?.price.currency ?? "EUR";

  async function reserveWindow(slotId: string) {
    const slot = SLOTS.find((s) => s.id === slotId) ?? SLOTS[0];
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

  async function addHybridBundleToCart() {
    if (!primaryProduct) return;
    setBusy(true);
    try {
      const current =
        cart ??
        (await shopApi<Cart>("/store-api/checkout/cart", {
          session: localStorage.getItem("rac-session") || "storefront",
        }));
      const items = [
        {
          referencedId: primaryProduct.id,
          quantity: 1,
          offer: {
            lineId: `line-phys-${profile}`,
            offerId: profile,
            offerVersion: 1,
            subject: {
              tenant: shopTenant,
              source: "catalog",
              resourceType: "product",
              id: primaryProduct.id,
              version: "1",
            },
            commitment: {
              kind: includeRental ? "loan_and_return" : "deliver",
            },
            charge: { kind: "once" },
            ...(includeRental
              ? {
                  term: {
                    startEpochSecs: activeSlot.startsAt,
                    endEpochSecs: activeSlot.endsAt,
                  },
                }
              : {}),
          },
        },
        {
          referencedId: primaryProduct.id,
          quantity: 1,
          offer: {
            lineId: `line-cap-${selectedSlot}`,
            offerId: profile,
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
            commitment: { kind: "reserve_window" },
            charge: { kind: "once" },
            term: {
              startEpochSecs: activeSlot.startsAt,
              endEpochSecs: activeSlot.endsAt,
            },
          },
        },
        {
          referencedId: primaryProduct.id,
          quantity: 1,
          offer: {
            lineId: `line-ent-${profile}`,
            offerId: profile,
            offerVersion: 1,
            subject: {
              tenant: shopTenant,
              source: "orders",
              resourceType: "entitlement",
              id: `portal-${profile}`,
              version: "1",
            },
            commitment: { kind: "grant_access" },
            charge: { kind: "recurring", period: "month", timing: "advance" },
          },
        },
      ];
      const nextCart = await shopApi<Cart>(
        "/store-api/checkout/cart/line-item",
        { items },
        current.token,
      );
      save(nextCart);
      setStatusNote(
        t("bundleAddedStatus", { count: items.length, slot: activeSlot.label }),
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
                tone={profile === item.id ? "primary" : "secondary"}
                onClick={() => {
                  setProfile(item.id);
                  location.hash = `#commerce-flow/${encodeURIComponent(item.id)}`;
                }}
              >
                {item.id}
              </Button>
            ))}
          </div>
        </div>
        {statusNote && <Notice tone="neutral">{statusNote}</Notice>}
      </section>

      <OfferPart
        locale={locale}
        bundleId={primaryProduct?.id ?? "bundle-1"}
        title={primaryProduct?.name ?? profile}
        currency={currency}
        totalPrice={primaryProduct ? primaryProduct.price : 129}
        lines={[
          {
            id: "line-phys",
            label: primaryProduct?.name ?? t("physicalKind"),
            commitment: includeRental ? "loan_and_return" : "deliver",
            charge: "once",
            price: primaryProduct ? primaryProduct.price : 79,
            currency,
          },
          {
            id: "line-ent",
            label: t("digitalKind"),
            commitment: "grant_access",
            charge: "recurring",
            price: 30,
            currency,
          },
          {
            id: "line-cap",
            label: `${t("reserveSlot")} (${activeSlot.label})`,
            commitment: "reserve_window",
            charge: "once",
            price: 20,
            currency,
          },
        ]}
        onAddToCart={() => {
          if (!busy) void addHybridBundleToCart();
        }}
      />

      <SlotPart
        locale={locale}
        resourceKey={resourceKey}
        title={t("reserveSlot")}
        slots={SLOTS.map((slot) => ({
          id: slot.id,
          label: slot.label,
          remaining: slotRemaining(slot.startsAt, slot.endsAt),
          total: poolTotal,
          selected: selectedSlot === slot.id,
        }))}
        onSelect={({ value }) => {
          if (!busy) void reserveWindow(value);
        }}
      />

      <EntPart
        locale={locale}
        holderLabel={shopTenant}
        entitlements={
          entitlements.length
            ? entitlements.map((e) => ({
                id: e.id,
                subjectLabel: e.subjectId,
                state: e.state,
                usedCount: e.usedCount,
                maxUses: e.maxUses,
              }))
            : [
                {
                  id: "preview-pass",
                  subjectLabel: t("entitlements"),
                  state: "active",
                  usedCount: 0,
                  maxUses: 5,
                },
              ]
        }
      />

      <MeterPart
        locale={locale}
        title={t("usageMeter")}
        periodKey="2026-12"
        unit="kWh"
        consumed={140}
        included={100}
        ratedCharge={12}
        currency={currency}
      />

      <CommerceFlow
        profileId={profile}
        tenant={shopTenant}
        locale={locale}
        onSelectAction={async (_task, action) => {
          if (action.operation === "commerce.capacity.reserve") {
            await reserveWindow(selectedSlot);
            return;
          }
          if (
            action.operation === "checkout.complete" ||
            action.operation === "cart.offer"
          ) {
            await addHybridBundleToCart();
            return;
          }
          setStatusNote(
            t("actionExecutedStatus", { op: action.operation, state: "ready" }),
          );
        }}
      />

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
