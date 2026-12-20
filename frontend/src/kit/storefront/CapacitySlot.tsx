/** Capacity slot picker part: renders bookable/rental time windows backed by PostgreSQL capacity pools. */
import { z } from "zod";
import { Button } from "../ui";
import { definePart, locale } from "./contract";
import { storefrontText } from "./storefront-i18n";

const slotSchema = z.object({
  id: z.string().min(1).max(200),
  label: z.string().min(1).max(200),
  remaining: z.number().int().min(0),
  total: z.number().int().min(1),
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
  config: z.object({
    resourceKey: z.string().min(1).max(200),
  }),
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
              <strong>{slot.label}</strong>
              <small>
                {t("slotsRemaining", {
                  remaining: slot.remaining,
                  total: slot.total,
                })}
              </small>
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
