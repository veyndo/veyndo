/** Storefront business-model hub: chooses one published offer and shows its live flow and the trusted Glass surface. */
import { useEffect, useState } from "react";
import { storefrontText } from "../../kit/storefront";
import { Button } from "../../kit/ui";
import { shopApi } from "../../shared/api/shop-api";
import { TrustedHostShell } from "../../shared/glass";
import { OfferFlow } from "../../shared/commerce/offer-flow";
import { useOfferModels } from "../../shared/commerce/offer-session";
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
  const { models = [] } = useOfferModels();
  const [picked, setPicked] = useState(initialProfile);
  useEffect(() => {
    if (initialProfile) setPicked(initialProfile);
  }, [initialProfile]);
  const profile = picked || (models.length === 1 ? models[0].id : "");

  return (
    <main className="shop-content" aria-label={t("businessModels")}>
      <section className="panel" aria-label={t("businessModels")}>
        <div className="vy-sf-flow-head">
          <h1>{t("businessModels")}</h1>
          <div className="vy-sf-flow-actions">
            {models.map((item) => (
              <Button
                key={item.id}
                type="button"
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
        </div>
      </section>

      {profile && (
        <OfferFlow
          key={profile}
          profile={profile}
          products={products}
          locale={locale}
        />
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
