/** The built-in controls of a surface in the designer: the offers are live and read-only; what belongs to a signed-in person is named, because a preview has nobody's records. */
import type { ReactNode } from "react";
import OfferDirectory from "../../../../frontend/src/shared/commerce/OfferDirectory";
import {
  isSurface,
  type Surface,
} from "../../../../frontend/src/shared/commerce/surfaces";
import { commerceSections, type CommerceLayout } from "../commerce-layout";
import { commerceTitle } from "./commerce-layout-draft";

/** The surface of a layout; the product and category pages show the catalogue instead. */
export const surfaceOf = (kind?: CommerceLayout): Surface | undefined =>
  kind && isSurface(kind) ? kind : undefined;

export function nativeSurface(
  surface: Surface,
  language: string,
  hint: string,
): Record<string, ReactNode> {
  return Object.fromEntries(
    commerceSections[surface].map((id) => {
      const title = commerceTitle(id, language);
      return [
        id,
        id === "offers" ? (
          <OfferDirectory
            surface={surface}
            locale={language}
            heading={commerceTitle(surface, language)}
          />
        ) : (
          <section className="vy-sf-entitlements" aria-label={title}>
            <div className="vy-sf-entitlements-head">
              <h3>{title}</h3>
            </div>
            <p>{hint}</p>
          </section>
        ),
      ];
    }),
  );
}
