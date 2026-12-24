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
import {
  chargeText,
  commitmentText,
  momentText,
  money,
  storefrontText,
} from "./storefront-i18n";

const offerLine = z.object({
  id: z.string().min(1).max(200),
  label: z.string().min(1).max(300),
  /** Left out when the source names none; a line never claims a promise nobody stated. */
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
    .optional(),
  charge: z
    .enum(["once", "recurring", "metered", "usage", "milestone"])
    .optional(),
  /** Left out when the price is not known; it is never shown as zero. */
  price: amount.optional(),
  /** The currency of the price; a price without one is not shown. */
  currency: currency.optional(),
});

export const offerBundle = definePart({
  id: "offer-bundle",
  version: 1,
  schema: z.object({
    locale,
    bundleId: z.string().min(1).max(200),
    title: z.string().min(1).max(300),
    /** What the shop says about the offer, below its name. */
    description: z.string().min(1).max(4000).optional(),
    lines: z.array(offerLine).min(1).max(20),
    totalPrice: amount.optional(),
    currency: currency.optional(),
    /** Left out while the lines are only offered; otherwise they are quoted to somebody or already agreed. */
    stage: z.enum(["quote", "agreement"]).optional(),
    /** Until when a quote binds the shop, in seconds since 1970. */
    validUntil: z.number().int().min(0).optional(),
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
    description,
    lines,
    totalPrice,
    currency: curr,
    stage,
    validUntil,
    onAddToCart,
    onOpen,
  }) {
    const t = storefrontText(language);
    return (
      <section className="vy-sf-bundle" aria-label={title}>
        <div className="vy-sf-bundle-head">
          <span className="vy-sf-kicker">
            {t(
              stage === "quote"
                ? "offerQuote"
                : stage === "agreement"
                  ? "offerAgreement"
                  : "offerBundle",
            )}
          </span>
          <h3>{title}</h3>
          {totalPrice !== undefined && curr && (
            <strong>{money(language, curr, totalPrice)}</strong>
          )}
          {validUntil !== undefined && (
            <small>
              {t("validUntil", { time: momentText(language, validUntil) })}
            </small>
          )}
        </div>
        {description && <p>{description}</p>}
        <ul className="vy-sf-bundle-lines">
          {lines.map((line) => (
            <li key={line.id} className="vy-sf-bundle-line">
              <div>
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
                {(line.commitment || line.charge) && (
                  <span className="vy-sf-badge">
                    {/* What is promised and how it is charged; one word when both say the same. */}
                    {[
                      ...new Set(
                        [
                          line.commitment && commitmentText(t, line.commitment),
                          line.charge && chargeText(t, line.charge),
                        ].filter(Boolean),
                      ),
                    ].join(" · ")}
                  </span>
                )}
              </div>
              {line.price !== undefined && line.currency && (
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
