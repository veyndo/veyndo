/** Storefront business-model hub: chooses one published offer and shows its live sections, declared buyer actions and trusted Glass surface. */
import { useEffect, useState } from "react";
import { CommerceFlow, storefrontText } from "../../kit/storefront";
import { Button, Notice } from "../../kit/ui";
import { TrustedHostShell } from "../../shared/glass";
import {
  buyerVerb,
  useBuyerActions,
} from "../../shared/commerce/buyer-actions";
import {
  addOffer,
  CapacityPanel,
  EntitlementPanel,
  OfferPanel,
  UsagePanel,
  type PanelNotice,
} from "../../shared/commerce/OfferPanels";
import {
  useCapacity,
  useOffer,
  useOfferModels,
} from "../../shared/commerce/offer-session";
import { useStorefront } from "./StorefrontContext";

export default function ModularStorefrontPage({
  initialProfile,
  locale,
}: {
  initialProfile: string;
  locale: string;
}) {
  const { shopTenant, products } = useStorefront();
  const t = storefrontText(locale);
  const { models = [] } = useOfferModels();
  const [picked, setPicked] = useState(initialProfile);
  const [productId, setProductId] = useState("");
  const [pickedResource, setPickedResource] = useState("");
  const [notice, setNotice] = useState<PanelNotice>();
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (initialProfile) setPicked(initialProfile);
  }, [initialProfile]);

  const profile = picked || (models.length === 1 ? models[0].id : "");
  const offer = useOffer(profile, products, productId);
  const { model, resources } = offer;
  const resource = resources.includes(pickedResource)
    ? pickedResource
    : (resources[0] ?? "");
  const capacity = useCapacity(resource);
  const runBuyerAction = useBuyerActions(model, locale);

  /** Runs what a declared action really does here; anything else says that it is not available. */
  async function run(operation: string): Promise<PanelNotice | undefined> {
    const reserves =
      operation === "commerce.capacity.reserve" ||
      buyerVerb(operation) === "reserve_allocation";
    if (reserves) {
      const slot = resource ? offer.windowOf(resource)?.slot : undefined;
      if (!resource || !capacity.pool || !capacity.reserve)
        return { tone: "neutral", text: t("capacityUnavailable") };
      if (!slot) return { tone: "neutral", text: t("slotRequiredForCart") };
      try {
        await capacity.reserve(slot);
        return {
          tone: "neutral",
          text: t("slotReservedStatus", { slot: slot.label }),
        };
      } catch {
        return {
          tone: "danger",
          text: t("slotReserveFailed", { slot: slot.label }),
        };
      }
    }
    if (operation === "checkout.complete" || operation === "cart.offer")
      return addOffer(offer, t);
    const outcome = await runBuyerAction(operation);
    if (outcome.kind === "unavailable")
      return {
        tone: "neutral",
        text: t("actionNotHere", { action: operation }),
      };
    if (outcome.kind === "refused")
      return {
        tone: "danger",
        text: t("actionRefused", { action: operation, reason: outcome.reason }),
      };
    if (outcome.kind === "quoted")
      return {
        tone: "neutral",
        text: t("quoteReady", { action: operation, total: outcome.total }),
      };
    const { receipt } = outcome;
    const proof = [...receipt.events, ...receipt.affectedIds, outcome.total]
      .filter(Boolean)
      .join(" · ");
    return {
      tone: "neutral",
      text: `${t("actionDone", { action: operation })} ${t("actionReceipt")}: ${proof || receipt.idempotencyKey}`,
    };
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
                  setPicked(item.id);
                  setProductId("");
                  setNotice(undefined);
                  location.hash = `#commerce-flow/${encodeURIComponent(item.id)}`;
                }}
              >
                {item.title || item.id}
              </Button>
            ))}
          </div>
        </div>
        {notice && <Notice tone={notice.tone}>{notice.text}</Notice>}
      </section>

      {profile && (
        <OfferPanel
          key={profile}
          offer={offer}
          locale={locale}
          onProduct={setProductId}
        />
      )}
      {resources.length > 1 && (
        <section aria-label={t("reserveSlot")}>
          {resources.map((key) => (
            <Button
              type="button"
              key={key}
              tone={resource === key ? "primary" : "secondary"}
              onClick={() => setPickedResource(key)}
            >
              {key} {offer.windowOf(key)?.id && offer.windowOf(key)?.slot.label}
            </Button>
          ))}
        </section>
      )}
      {resource && (
        <CapacityPanel
          key={`${profile}:${resource}`}
          resource={resource}
          slots={offer.slots}
          locale={locale}
        />
      )}
      {offer.lines.some((line) => line.commitment === "grant_access") && (
        <EntitlementPanel locale={locale} />
      )}
      {offer.lines.some((line) => line.commitment === "meter_usage") && (
        <UsagePanel locale={locale} modelId={profile} />
      )}

      {profile && (
        <CommerceFlow
          profileId={profile}
          tenant={shopTenant}
          locale={locale}
          onSelectAction={(_task, action) => {
            if (busy) return;
            setBusy(true);
            // An earlier result must not read as the outcome of this action.
            setNotice(undefined);
            void run(action.operation)
              .then(setNotice)
              .finally(() => setBusy(false));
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
