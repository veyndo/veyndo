/** Offer bundle part: what an offer includes, in the words of a buyer, with the price of every line and of the whole. */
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
  chargePeriods,
  everyPeriodText,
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
  /** The interval a line is charged by; left out where nobody agreed one. */
  period: z.enum(chargePeriods).optional(),
  /** One sentence below the line, such as its booked time or what usage costs. */
  note: z.string().min(1).max(400).optional(),
  /** Left out when the price is not known; it is never shown as zero. */
  price: amount.optional(),
  /** The currency of the price; a price without one is not shown. */
  currency: currency.optional(),
});
type Line = z.infer<typeof offerLine>;
const used = ({ commitment, charge }: Line) =>
  charge === "usage" ||
  charge === "metered" ||
  commitment === "meter_usage" ||
  commitment === "process_usage";

/** The one or two words that tell a buyer more than the name of the line does; most lines need none. */
function hint(line: Line, lines: Line[], t: ReturnType<typeof storefrontText>) {
  const label = line.label.toLowerCase();
  // "Espresso machine, on loan" needs nobody to repeat that it is on loan.
  const unsaid = (word: string, ...same: string[]) =>
    [word, ...same].some((one) => label.includes(one.toLowerCase()))
      ? ""
      : word;
  const kind = () => {
    switch (line.commitment) {
      case "loan_and_return":
        return line.price
          ? unsaid(t("hiredKind"), t("rentalKind"))
          : unsaid(t("rentalKind"), t("hiredKind"));
      case "deliver":
        // Beside something borrowed it matters what the buyer keeps.
        return lines.some((one) => one.commitment === "loan_and_return")
          ? t("physicalKind")
          : "";
      case "reserve_window":
        return line.note ? "" : t("bookingKind");
      case "provide_service":
        return t("serviceKind");
      case "quote_agreement":
        return t("quoteKind");
      default:
        return "";
    }
  };
  return [
    kind(),
    line.charge === "recurring" ? everyPeriodText(t, line.period) : "",
  ]
    .filter(Boolean)
    .join(" · ");
}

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
    const priceOf = (line: Line) =>
      used(line) && !line.price
        ? t("priceByUsage")
        : line.price === undefined || !line.currency
          ? ""
          : line.price === 0 && lines.length > 1
            ? t("priceIncluded")
            : money(language, line.currency, line.price);
    // An offer that costs nothing but its usage has no price of its own.
    const priced =
      totalPrice !== undefined && (totalPrice || !lines.some(used));
    return (
      <section className="vy-sf-bundle" aria-label={title}>
        <div className="vy-sf-bundle-head">
          {stage && (
            <span className="vy-sf-kicker">
              {t(stage === "quote" ? "offerQuote" : "offerAgreement")}
            </span>
          )}
          <h3>{title}</h3>
          {priced && curr && (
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
          {lines.map((line) => {
            const about = hint(line, lines, t);
            const price = priceOf(line);
            return (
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
                  {about && <span className="vy-sf-badge">{about}</span>}
                  {line.note && <small>{line.note}</small>}
                </div>
                {price && <strong>{price}</strong>}
              </li>
            );
          })}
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
