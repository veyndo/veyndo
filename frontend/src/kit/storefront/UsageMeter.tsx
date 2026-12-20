/** Metered usage part: shows verified consumption, free quota allowance and server-rated charges. */
import { z } from "zod";
import { amount, currency, definePart, locale } from "./contract";
import { money, storefrontText } from "./storefront-i18n";

export const usageMeter = definePart({
  id: "usage-meter",
  version: 1,
  schema: z.object({
    locale,
    title: z.string().min(1).max(300),
    periodKey: z.string().min(1).max(60),
    unit: z.string().min(1).max(40),
    consumed: z.number().min(0),
    included: z.number().min(0).default(0),
    ratedCharge: amount,
    currency,
  }),
  config: z.object({
    periodKey: z.string().min(1).max(60).default("2026-12"),
  }),
  Component: function UsageMeter({
    locale: language,
    title,
    periodKey,
    unit,
    consumed,
    included,
    ratedCharge,
    currency: curr,
  }) {
    const t = storefrontText(language);
    return (
      <section className="vy-sf-meter" aria-label={title}>
        <span className="vy-sf-kicker">
          {t("usageMeter")} · {t("period")}: {periodKey}
        </span>
        <div className="vy-sf-meter-row">
          <div>
            <h3>{title}</h3>
            <small>{t("includedQuota", { included, unit })}</small>
          </div>
          <div className="vy-sf-meter-values">
            <strong>
              {consumed} {unit}
            </strong>
            <span>{money(language, curr, ratedCharge)}</span>
          </div>
        </div>
      </section>
    );
  },
});
