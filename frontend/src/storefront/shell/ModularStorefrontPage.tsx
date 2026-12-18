/** Storefront modular business-model showcase: combines live catalog items, offer bundles, capacity slots, entitlements, usage meters and TaskSpec flows without AI. */
import { useEffect, useState } from "react";
import {
  capacitySlot,
  CommerceFlow,
  entitlementList,
  offerBundle,
  storefrontText,
  usageMeter,
} from "../../kit/storefront";
import { Button, Notice } from "../../kit/ui";
import { useStorefront } from "./StorefrontContext";

const STOREFRONT_PROFILES = [
  "combined-messdienst",
  "physical-goods",
  "digital-access",
  "rental",
  "subscription",
  "usage-billing",
  "booking-capacity",
  "marketplace",
] as const;

type EntitlementRow = {
  id: string;
  subjectId: string;
  state: "pending" | "active" | "suspended" | "revoked" | "expired";
  usedCount: number;
  maxUses?: number;
};

export default function ModularStorefrontPage({
  initialProfile,
  locale,
}: {
  initialProfile: string;
  locale: string;
}) {
  const { shopTenant, products, add, openBag, cart } = useStorefront();
  const t = storefrontText(locale);
  const [profile, setProfile] = useState(
    STOREFRONT_PROFILES.includes(initialProfile as (typeof STOREFRONT_PROFILES)[number])
      ? initialProfile
      : "combined-messdienst",
  );
  const [selectedSlot, setSelectedSlot] = useState("slot-0900");
  const [entitlements, setEntitlements] = useState<EntitlementRow[]>([]);
  const [statusNote, setStatusNote] = useState("");

  useEffect(() => {
    fetch(`/store-api/commerce/entitlements/${encodeURIComponent(cart?.id || "nordmess-holder")}`, {
      headers: { "x-tenant": shopTenant },
    })
      .then((res) => (res.ok ? res.json() : { entitlements: [] }))
      .then((data: { entitlements?: EntitlementRow[] }) =>
        setEntitlements(data.entitlements ?? []),
      )
      .catch(() => setEntitlements([]));
  }, [shopTenant, cart?.id]);

  const primaryProduct = products[0];
  const OfferPart = offerBundle.Component;
  const SlotPart = capacitySlot.Component;
  const EntPart = entitlementList.Component;
  const MeterPart = usageMeter.Component;
  const currency = cart?.price.currency ?? "EUR";

  return (
    <main className="shop-content" aria-label={t("businessModels")}>
      <section className="panel" aria-label={t("businessModels")}>
        <div className="vy-sf-flow-head">
          <h1>{t("businessModels")}</h1>
          <div className="vy-sf-flow-actions">
            {STOREFRONT_PROFILES.map((id) => (
              <Button
                key={id}
                type="button"
                tone={profile === id ? "primary" : "secondary"}
                onClick={() => {
                  setProfile(id);
                  location.hash = `#commerce-flow/${id}`;
                }}
              >
                {id}
              </Button>
            ))}
          </div>
        </div>
        {statusNote && <Notice tone="neutral">{statusNote}</Notice>}
      </section>

      <OfferPart
        locale={locale}
        bundleId={primaryProduct?.id ?? "bundle-1"}
        title={primaryProduct?.name ?? t("offerBundle")}
        currency={currency}
        totalPrice={primaryProduct ? primaryProduct.price : 129}
        lines={[
          {
            id: "line-phys",
            label: primaryProduct?.name ?? t("physicalKind"),
            commitment: "deliver",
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
            id: "line-meter",
            label: t("meteredKind"),
            commitment: "process_usage",
            charge: "metered",
            price: 20,
            currency,
          },
        ]}
        onAddToCart={async () => {
          if (primaryProduct) {
            await add(primaryProduct.id, 1);
            openBag();
          }
        }}
      />

      <SlotPart
        locale={locale}
        resourceKey="nordmess-montage"
        title={t("reserveSlot")}
        slots={[
          {
            id: "slot-0900",
            label: "09:00 - 11:00",
            remaining: 3,
            total: 4,
            selected: selectedSlot === "slot-0900",
          },
          {
            id: "slot-1300",
            label: "13:00 - 15:00",
            remaining: 2,
            total: 4,
            selected: selectedSlot === "slot-1300",
          },
        ]}
        onSelect={({ value }) => {
          setSelectedSlot(value);
          setStatusNote(t("slotSelectedStatus", { slot: value }));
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

      <CommerceFlow profileId={profile} tenant={shopTenant} locale={locale} />
    </main>
  );
}
