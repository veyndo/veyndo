/** Capacity slot picker part: bookable and rental time windows with the live free capacity of their pool. */
import { z } from "zod";
import { Button } from "../ui";
import { definePart, locale, modelId } from "./contract";
import { storefrontText, windowText } from "./storefront-i18n";

const slotSchema = z.object({
  id: z.string().min(1).max(200),
  /**
   * Without a label the window names itself by its times, in the reader's
   * language; without times either, the numbers are the ones of this moment.
   */
  label: z.string().min(1).max(200).optional(),
  startsAt: z.number().int().min(0).optional(),
  endsAt: z.number().int().min(0).optional(),
  /** How much is free; both numbers are left out when the source states none. */
  remaining: z.number().int().min(0).optional(),
  total: z.number().int().min(1).optional(),
  /** How much of the pool the shown booking takes. */
  held: z.number().int().min(1).optional(),
  selected: z.boolean().default(false),
});

export const capacitySlot = definePart({
  id: "capacity-slot",
  version: 1,
  schema: z.object({
    locale,
    resourceKey: z.string().min(1).max(200),
    title: z.string().min(1).max(300),
    slots: z.array(slotSchema).min(1).max(24),
  }),
  config: z
    .object({
      /** The offer line whose pool and times are shown; it follows the published offer. */
      modelId,
      lineId: z.string().min(1).max(200).meta({ format: "offer-line" }),
      /** One capacity pool by its key, independent of an offer. */
      resourceKey: z.string().min(1).max(200),
    })
    .partial()
    .refine(
      (c) => c.resourceKey || (c.modelId && c.lineId),
      "Choose an offer line or a capacity pool",
    ),
  Component: function CapacitySlot({
    locale: language,
    resourceKey,
    title,
    slots,
    onSelect,
  }) {
    const t = storefrontText(language);
    return (
      <section className="vy-sf-slots" aria-label={title}>
        <div className="vy-sf-slots-head">
          <span className="vy-sf-kicker">{resourceKey}</span>
          <h3>{title}</h3>
        </div>
        <div className="vy-sf-slot-grid" role="list">
          {slots.map((slot) => (
            <div
              key={slot.id}
              role="listitem"
              className="vy-sf-slot-card"
              data-selected={slot.selected || undefined}
            >
              <strong>
                {slot.label ??
                  (slot.startsAt !== undefined && slot.endsAt !== undefined
                    ? windowText(language, slot.startsAt, slot.endsAt)
                    : t("rightNow"))}
              </strong>
              {slot.remaining !== undefined && slot.total !== undefined && (
                <small>
                  {t("slotsRemaining", {
                    remaining: slot.remaining,
                    total: slot.total,
                  })}
                </small>
              )}
              {slot.held !== undefined && (
                <small>{t("slotHeld", { count: slot.held })}</small>
              )}
              {onSelect && (
                <Button
                  type="button"
                  tone={slot.selected ? "primary" : "secondary"}
                  disabled={slot.remaining === 0}
                  onClick={() =>
                    onSelect({ group: resourceKey, value: slot.id })
                  }
                >
                  {t("reserveSlot")}
                </Button>
              )}
            </div>
          ))}
        </div>
      </section>
    );
  },
});
