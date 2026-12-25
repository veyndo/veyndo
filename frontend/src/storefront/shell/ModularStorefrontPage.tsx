/** The page of all offers a shop sells: the visitor chooses one and buys it in the shared offer flow. An offer the address names opens even while the shop does not list it. */
import { useEffect, useState } from "react";
import { storefrontText } from "../../kit/storefront";
import { Button } from "../../kit/ui";
import { shopApi } from "../../shared/api/shop-api";
import { TrustedHostShell } from "../../shared/glass";
import { OfferFlow } from "../../shared/commerce/offer-flow";
import { useOfferModels } from "../../shared/commerce/offer-session";
import { publishedOffers } from "../../shared/commerce/surfaces";
import { useStorefront } from "./StorefrontContext";

export default function ModularStorefrontPage({
  initialProfile,
  locale,
}: {
  initialProfile: string;
  locale: string;
}) {
  const { shopTenant, products } = useStorefront();
  const t = storefrontText(locale);
  const { models } = useOfferModels();
  const offers = publishedOffers(models ?? []);
  const [picked, setPicked] = useState(initialProfile);
  useEffect(() => {
    if (initialProfile) setPicked(initialProfile);
  }, [initialProfile]);
  const profile = picked || (offers[0]?.id ?? "");

  return (
    <main className="shop-content vy-sf-directory" aria-label={t("offers")}>
      <div className="vy-sf-flow-head">
        {/* A single offer is named by its own title. */}
        <h1 className={offers.length > 1 ? undefined : "vy-visually-hidden"}>
          {t("offers")}
        </h1>
        {offers.length > 1 && (
          <div className="vy-sf-flow-actions">
            {offers.map((item) => (
              <Button
                key={item.id}
                type="button"
                aria-pressed={profile === item.id}
                tone={profile === item.id ? "primary" : "secondary"}
                onClick={() => {
                  setPicked(item.id);
                  location.hash = `#commerce-flow/${encodeURIComponent(item.id)}`;
                }}
              >
                {item.title || item.id}
              </Button>
            ))}
          </div>
        )}
      </div>

      {profile ? (
        <OfferFlow
          key={profile}
          profile={profile}
          products={products}
          locale={locale}
        />
      ) : (
        models && <p role="status">{t("offersNone")}</p>
      )}

      <TrustedHostShell
        request={(path, body, method) => shopApi(path, body, undefined, method)}
        tenant={shopTenant}
        mode="storefront"
        surface={
          new URLSearchParams(location.search).get("glassSurface") === "embed"
            ? "embed"
            : "storefront"
        }
      />
    </main>
  );
}
