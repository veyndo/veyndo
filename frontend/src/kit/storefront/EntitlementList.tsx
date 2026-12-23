/** Entitlement list part: renders digital access passes, quota usage and live status transitions. */
import { z } from "zod";
import { Button } from "../ui";
import { definePart, locale } from "./contract";
import { storefrontText } from "./storefront-i18n";

const entitlementSchema = z.object({
  id: z.string().min(1).max(200),
  subjectLabel: z.string().min(1).max(300),
  /** `ended` is over as agreed, `revoked` was taken back. */
  state: z.enum([
    "pending",
    "active",
    "suspended",
    "revoked",
    "expired",
    "ended",
  ]),
  /** One sentence beside the state: what the right waits for or since when it is over. */
  note: z.string().min(1).max(400).optional(),
  usedCount: z.number().int().min(0).default(0),
  maxUses: z.number().int().min(1).optional(),
});

export const entitlementList = definePart({
  id: "entitlement-list",
  version: 1,
  schema: z.object({
    locale,
    holderLabel: z.string().min(1).max(200),
    entitlements: z.array(entitlementSchema).max(50),
  }),
  config: z.object({
    /** A heading above the list; without one the buyer reads "Your account". */
    holderLabel: z.string().min(1).max(200).optional(),
  }),
  Component: function EntitlementList({
    locale: language,
    holderLabel,
    entitlements,
    onOpen,
  }) {
    const t = storefrontText(language);
    const stateLabel = (s: z.infer<typeof entitlementSchema>["state"]) => {
      if (s === "active") return t("activeState");
      if (s === "suspended") return t("suspendedState");
      if (s === "revoked") return t("revokedState");
      if (s === "expired") return t("expiredState");
      if (s === "ended") return t("endedState");
      return t("pendingState");
    };
    return (
      <section className="vy-sf-entitlements" aria-label={t("entitlements")}>
        <div className="vy-sf-entitlements-head">
          <span className="vy-sf-kicker">{holderLabel}</span>
          <h3>{t("entitlements")}</h3>
        </div>
        <ul className="vy-sf-entitlement-rows">
          {entitlements.map((item) => (
            <li key={item.id} className="vy-sf-entitlement-row">
              <div>
                <strong>{item.subjectLabel}</strong>
                {item.note && <small>{item.note}</small>}
                {item.maxUses !== undefined && (
                  <small>
                    {t("usesRemaining", {
                      used: item.usedCount,
                      max: item.maxUses,
                    })}
                  </small>
                )}
              </div>
              <span className="vy-sf-badge">{stateLabel(item.state)}</span>
              {onOpen && (
                <Button
                  type="button"
                  tone="secondary"
                  disabled={item.state !== "active"}
                  onClick={() => onOpen({ kind: "order", id: item.id })}
                >
                  {t("redeemAccess")}
                </Button>
              )}
            </li>
          ))}
        </ul>
      </section>
    );
  },
});
