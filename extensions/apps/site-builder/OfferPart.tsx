/** A placed offer section: binds the stored configuration to the shop's live offers and the buyer's own records. */
import { useState } from "react";
import {
  offerBundle,
  storefrontText,
  type RecordListKind,
} from "../../../frontend/src/kit/storefront";
import { Notice } from "../../../frontend/src/kit/ui";
import {
  bookableResources,
  lineResource,
  offerLines,
  readSlots,
} from "../../../frontend/src/shared/commerce/offer-model";
import {
  useOffer,
  useOfferModels,
  useShownPrice,
} from "../../../frontend/src/shared/commerce/offer-session";
import {
  CapacityPanel,
  EntitlementPanel,
  OfferPanel,
  Unmatched,
  UsagePanel,
} from "../../../frontend/src/shared/commerce/OfferPanels";
import { RecordPanel } from "../../../frontend/src/shared/commerce/RecordPanel";
import type { SiteProduct } from "./Renderer";

export type OfferConfig = {
  modelId?: string;
  lineId?: string;
  productId?: string;
  resourceKey?: string;
  holderLabel?: string;
  periodKey?: string;
  recordKind?: RecordListKind;
  heading?: string;
};
type Shared = { language: string; products: SiteProduct[] };

/** A published offer; the configured product counts only where the offer leaves it open. */
function PlacedOffer({
  modelId,
  productId = "",
  language,
  products,
}: Shared & { modelId: string; productId?: string }) {
  const [picked, setPicked] = useState("");
  const offer = useOffer(modelId, products, picked || productId);
  return <OfferPanel offer={offer} locale={language} onProduct={setPicked} />;
}

/** A single product shown as an offer of one delivery. */
function PlacedProduct({
  productId,
  language,
  products,
  onAdd,
}: Shared & {
  productId: string;
  onAdd?: (id: string, quantity?: number) => void;
}) {
  const t = storefrontText(language);
  const shownPrice = useShownPrice();
  const p = products.find((product) => product.id === productId);
  if (!p)
    return (
      <Unmatched
        shopper={t("offerUnavailable")}
        merchant={t("productUnmatched", { key: productId })}
      />
    );
  const currency = p.currency ?? "EUR";
  const price = shownPrice(p).unitPrice;
  const Part = offerBundle.Component;
  return (
    <Part
      locale={language}
      bundleId={p.id}
      title={p.name}
      currency={currency}
      totalPrice={price}
      lines={[
        {
          id: p.id,
          label: p.name,
          commitment: "deliver",
          charge: "once",
          price,
          currency,
        },
      ]}
      onAddToCart={
        onAdd ? ({ productId: id, quantity }) => onAdd(id, quantity) : undefined
      }
    />
  );
}

/** The times of one offer line, or of one pool in every offer that books it. */
function PlacedCapacity({
  modelId,
  lineId,
  resourceKey,
  language,
}: OfferConfig & { language: string }) {
  const t = storefrontText(language);
  const { models, error } = useOfferModels();
  if (error) return <Notice>{t("liveDataFailed")}</Notice>;
  if (!models) return <p role="status">{t("loading")}</p>;
  const model = models.find((m) => m.id === modelId);
  const line = offerLines(model).find((l) => l.lineId === lineId);
  // A section bound to an offer line never shows another pool when that line is gone.
  const resource =
    modelId && lineId
      ? model && line && lineResource(model, line)
      : resourceKey;
  if (!resource)
    return (
      <Unmatched
        shopper={t("offerUnavailable")}
        merchant={
          model
            ? t("lineUnmatched", { line: lineId ?? "" })
            : t("modelUnmatched", { model: modelId ?? "" })
        }
      />
    );
  const offers = model
    ? [model]
    : models.filter((m) => bookableResources(m).includes(resource));
  const slots = offers
    .flatMap(readSlots)
    .filter((slot, i, all) => all.findIndex((s) => s.id === slot.id) === i);
  return (
    <CapacityPanel
      key={resource}
      resource={resource}
      slots={slots}
      locale={language}
      title={model?.title}
    />
  );
}

export default function OfferPart({
  id,
  config,
  language,
  products,
  onAdd,
}: Shared & {
  id: string;
  config: OfferConfig;
  onAdd?: (id: string, quantity?: number) => void;
}) {
  if (id === "capacity-slot")
    return <PlacedCapacity {...config} language={language} />;
  if (id === "entitlement-list")
    return (
      <EntitlementPanel
        locale={language}
        // Sections placed before the heading became optional stored the word "account".
        holderLabel={
          config.holderLabel === "account" ? undefined : config.holderLabel
        }
      />
    );
  if (id === "record-list")
    return (
      <RecordPanel
        locale={language}
        kind={config.recordKind ?? "rentals"}
        heading={config.heading}
      />
    );
  if (id === "usage-meter")
    return (
      <UsagePanel
        locale={language}
        modelId={config.modelId}
        periodKey={config.periodKey}
      />
    );
  return config.modelId ? (
    <PlacedOffer
      key={config.modelId}
      modelId={config.modelId}
      productId={config.productId}
      language={language}
      products={products}
    />
  ) : (
    <PlacedProduct
      productId={config.productId ?? ""}
      language={language}
      products={products}
      onAdd={onAdd}
    />
  );
}
