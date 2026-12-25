/** Metered usage part: shows verified consumption, free quota allowance and server-rated charges. */
import { z } from "zod";
import { amount, currency, definePart, locale, modelId } from "./contract";
import { money, periodText, storefrontText } from "./storefront-i18n";

export const usageMeter = definePart({
  id: "usage-meter",
  version: 1,
  schema: z.object({
    locale,
    title: z.string().min(1).max(300),
    periodKey: z.string().min(1).max(60),
    unit: z.string().min(1).max(40),
    consumed: z.number().min(0),
    included: z.number().min(0).optional(),
    /** Left out until the server has rated the period; it is never shown as zero. */
    ratedCharge: amount.optional(),
    /** The period is billed, but the reader has no right to see its charge. */
    chargeWithheld: z.boolean().optional(),
    currency: currency.optional(),
  }),
  config: z
    .object({
      /** The metered offer this section belongs to; it names the section and states the allowance. */
      modelId,
      /** A fixed period; without one the current period is shown. */
      periodKey: z.string().min(1).max(60),
    })
    .partial(),
  Component: function UsageMeter({
    locale: language,
    title,
    periodKey,
    unit,
    consumed,
    included,
    ratedCharge,
    chargeWithheld,
    currency: curr,
  }) {
    const t = storefrontText(language);
    return (
      <section
        className="vy-sf-meter"
        aria-label={`${t("usageMeter")}: ${title}`}
      >
        <span className="vy-sf-kicker">
          {t("usageMeter")} · {periodText(language, periodKey)}
        </span>
        <div className="vy-sf-meter-row">
          <div>
            <h3>{title}</h3>
            {included !== undefined && (
              <small>{t("includedQuota", { included, unit })}</small>
            )}
          </div>
          <div className="vy-sf-meter-values">
            <strong>
              {consumed} {unit}
            </strong>
            <span>
              {ratedCharge !== undefined && curr
                ? money(language, curr, ratedCharge)
                : t(chargeWithheld ? "usageChargeWithheld" : "usageUnrated")}
            </span>
          </div>
        </div>
      </section>
    );
  },
});
