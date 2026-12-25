/** The published offers of one surface: the reader chooses one and buys it in the shared offer flow. The offer pages, the company portal and the counter render exactly this. */
import { useState } from "react";
import { storefrontText } from "../../kit/storefront";
import { Button, Notice } from "../../kit/ui";
import { OfferFlow } from "./offer-flow";
import { useOfferModels, type OfferProduct } from "./offer-session";
import { surfaceOffers, type Surface } from "./surfaces";

export default function OfferDirectory({
  surface,
  locale,
  products,
  heading,
  chosen = "",
  onChoose,
  optional = false,
}: {
  surface: Surface;
  locale: string;
  products?: OfferProduct[];
  heading: string;
  /** The offer the page's address names. */
  chosen?: string;
  onChoose?: (model: string) => void;
  /** Leaves the section out while there is nothing to offer. A failed read is reported all the same. */
  optional?: boolean;
}) {
  const t = storefrontText(locale);
  const { models, error } = useOfferModels();
  const [picked, setPicked] = useState("");
  const offers = surfaceOffers(surface, models ?? []);
  const named = [picked, chosen].find((id) => offers.some((o) => o.id === id));
  const open = named ?? (offers.length === 1 ? offers[0].id : "");
  if (optional && !error && !offers.length) return null;
  return (
    <section className="vy-sf-directory" aria-label={heading}>
      <div className="vy-sf-flow-head">
        {/* On a page of its own a single offer is named by its own title. */}
        <h2
          className={
            onChoose && offers.length === 1 ? "vy-visually-hidden" : undefined
          }
        >
          {heading}
        </h2>
        {offers.length > 1 && (
          <div className="vy-sf-flow-actions">
            {offers.map((offer) => (
              <Button
                key={offer.id}
                type="button"
                aria-pressed={open === offer.id}
                tone={open === offer.id ? "primary" : "secondary"}
                onClick={() => {
                  setPicked(offer.id);
                  onChoose?.(offer.id);
                }}
              >
                {offer.title || offer.id}
              </Button>
            ))}
          </div>
        )}
      </div>
      {error ? (
        <Notice>{t("liveDataFailed")}</Notice>
      ) : !models ? (
        <p role="status">{t("loading")}</p>
      ) : (
        !offers.length && <p role="status">{t("offersNone")}</p>
      )}
      {open && (
        <OfferFlow
          key={open}
          profile={open}
          products={products}
          locale={locale}
        />
      )}
    </section>
  );
}
