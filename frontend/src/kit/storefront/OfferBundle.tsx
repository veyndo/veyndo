/** Composable offer bundle part: displays combined physical, digital, rental, subscription or metered lines cleanly. */
import { z } from "zod";
import { Button } from "../ui";
import {
  amount,
  currency,
  definePart,
  locale,
  modelId,
  productId,
} from "./contract";
import { money, storefrontText } from "./storefront-i18n";

const offerLine = z.object({
  id: z.string().min(1).max(200),
  label: z.string().min(1).max(300),
  commitment: z
    .enum([
      "deliver",
      "grant_access",
      "reserve_window",
      "loan_and_return",
      "process_usage",
      "provide_service",
      "meter_usage",
      "split_settlement",
      "quote_agreement",
    ])
    .default("deliver"),
  charge: z
    .enum(["once", "recurring", "metered", "usage", "milestone"])
    .default("once"),
  /** Left out when the price is not known; it is never shown as zero. */
  price: amount.optional(),
  currency,
});

export const offerBundle = definePart({
  id: "offer-bundle",
  version: 1,
  schema: z.object({
    locale,
    bundleId: z.string().min(1).max(200),
    title: z.string().min(1).max(300),
    lines: z.array(offerLine).min(1).max(20),
    totalPrice: amount.optional(),
    currency,
  }),
  config: z
    .object({
      /** The published offer to sell, always as a whole. */
      modelId,
      /** A single product, or the product of an offer whose model leaves it open. */
      productId,
    })
    .partial()
    .refine((c) => c.modelId || c.productId, "Choose an offer or a product"),
  Component: function OfferBundle({
    locale: language,
    bundleId,
    title,
    lines,
    totalPrice,
    currency: curr,
    onAddToCart,
    onOpen,
  }) {
    const t = storefrontText(language);
    const commitmentLabel = (c: z.infer<typeof offerLine>["commitment"]) => {
      if (c === "grant_access") return t("digitalKind");
      if (c === "loan_and_return" || c === "reserve_window")
        return t("rentalKind");
      if (c === "process_usage" || c === "meter_usage") return t("meteredKind");
      if (c === "provide_service") return t("serviceKind");
      if (c === "split_settlement") return t("splitKind");
      if (c === "quote_agreement") return t("quoteKind");
      return t("physicalKind");
    };
    const chargeLabel = (ch: z.infer<typeof offerLine>["charge"]) =>
      ch === "recurring"
        ? t("recurring")
        : ch === "metered" || ch === "usage"
          ? t("meteredKind")
          : ch === "milestone"
            ? t("milestoneCharge")
            : t("oneTime");

    return (
      <section className="vy-sf-bundle" aria-label={title}>
        <div className="vy-sf-bundle-head">
          <span className="vy-sf-kicker">{t("offerBundle")}</span>
          <h3>{title}</h3>
          {totalPrice !== undefined && (
            <strong>{money(language, curr, totalPrice)}</strong>
          )}
        </div>
        <ul className="vy-sf-bundle-lines">
          {lines.map((line) => (
            <li key={line.id} className="vy-sf-bundle-line">
              {onOpen ? (
                <button
                  type="button"
                  className="vy-sf-line-link"
                  onClick={() => onOpen({ kind: "line", id: line.id })}
                >
                  {line.label}
                </button>
              ) : (
                <span>{line.label}</span>
              )}
              <span className="vy-sf-badge">
                {commitmentLabel(line.commitment)} · {chargeLabel(line.charge)}
              </span>
              {line.price !== undefined && (
                <strong>{money(language, line.currency, line.price)}</strong>
              )}
            </li>
          ))}
        </ul>
        {onAddToCart && (
          <Button
            type="button"
            tone="primary"
            onClick={() => onAddToCart({ productId: bundleId, quantity: 1 })}
          >
            {t("addToCart")}
          </Button>
        )}
      </section>
    );
  },
});
