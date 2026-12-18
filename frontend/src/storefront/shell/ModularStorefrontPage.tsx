/** Tenant-scoped model selection, released frame or controlled tasks, and trusted offer acceptance. */
import { useEffect, useState } from "react";
import type { Surface, OfferSelection } from "@veyndo/ui-headless";
import { CommerceFlow, storefrontText } from "../../kit/storefront";
import { Button, Notice } from "../../kit/ui";
import { shopApi } from "../../shared/api/shop-api";
import { useStorefront } from "./StorefrontContext";
import { CommercialOffers } from "./CommercialOffers";

type Model = { id: string; title: string };

export default function ModularStorefrontPage({
  initialProfile,
  locale,
}: {
  initialProfile: string;
  locale: string;
}) {
  const { shopTenant } = useStorefront();
  return (
    <Models
      key={shopTenant}
      tenant={shopTenant}
      initialProfile={initialProfile}
      locale={locale}
    />
  );
}

function Models({
  tenant,
  initialProfile,
  locale,
}: {
  tenant: string;
  initialProfile: string;
  locale: string;
}) {
  const t = storefrontText(locale);
  const [models, setModels] = useState<Model[]>();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let active = true;
    shopApi<{ models: Model[] }>("/store-api/commerce/models")
      .then(({ models }) => {
        if (active) setModels(models);
      })
      .catch(() => {
        if (active) setFailed(true);
      });
    return () => {
      active = false;
    };
  }, []);
  const selected = models?.find(
    (item) =>
      encodeURIComponent(item.id) === initialProfile ||
      item.id === initialProfile,
  );
  return (
    <main className="shop-content" aria-label={t("businessModels")}>
      <h1>{t("businessModels")}</h1>
      <div className="vy-sf-flow-actions">
        {models?.map((item) => (
          <Button
            type="button"
            key={item.id}
            tone={selected === item ? "primary" : "secondary"}
            onClick={() => {
              location.hash = "#commerce-flow/" + encodeURIComponent(item.id);
            }}
          >
            {item.title || item.id}
          </Button>
        ))}
      </div>
      {failed || (models && initialProfile && !selected) ? (
        <Notice tone="danger">{t("loadFlowFailed")}</Notice>
      ) : (
        !models && <p role="status">{t("loading")}</p>
      )}
      {selected && (
        <Deployment
          key={selected.id}
          tenant={tenant}
          profileId={selected.id}
          locale={locale}
        />
      )}
    </main>
  );
}

function Deployment({
  tenant,
  profileId,
  locale,
}: {
  tenant: string;
  profileId: string;
  locale: string;
}) {
  const { cart } = useStorefront();
  const channel =
    new URLSearchParams(location.search).get("channel") ?? "default";
  const [surface, setSurface] = useState<Surface | null>();
  const [published, setPublished] = useState<string | null>();
  const t = storefrontText(locale);
  useEffect(() => {
    const abort = new AbortController();
    void shopApi<{ surface: Surface }>(
      `/store-api/commerce/tasks/${encodeURIComponent(profileId)}`,
    )
      .then(({ surface }) => {
        if (!abort.signal.aborted)
          setSurface(
            surface?.profileId === profileId &&
              surface.channel === "storefront" &&
              !surface.missingBindings.length
              ? surface
              : null,
          );
      })
      .catch(() => {
        if (!abort.signal.aborted) setSurface(null);
      });
    const path =
      "/store-api/commerce/experience/" + encodeURIComponent(profileId);
    void fetch(path, {
      headers: { "x-tenant": tenant },
      signal: abort.signal,
      cache: "no-store",
    })
      .then((response) => {
        const digest = response.headers.get("x-artifact-digest");
        void response.body?.cancel();
        if (response.status === 404) {
          setPublished(null);
          return;
        }
        if (!response.ok || !digest || !/^[a-f0-9]{64}$/.test(digest))
          throw Error("Invalid release");
        setPublished(
          path + "?" + new URLSearchParams({ shop: tenant, digest }),
        );
      })
      .catch(() => {
        if (!abort.signal.aborted) setPublished(null);
      });
    return () => abort.abort();
  }, [profileId, tenant]);
  if (surface === null)
    return <Notice tone="danger">{t("loadFlowFailed")}</Notice>;
  if (!surface || published === undefined)
    return <p role="status">{t("loading")}</p>;
  const render = (selection?: OfferSelection) => (
    <CommerceFlow
      {...{ profileId, tenant, locale, selection }}
      initialBundle={{
        profileId,
        surface,
        requiresAiSession: false,
        preservesHostChrome: true,
      }}
      publishedUrl={published ?? undefined}
      invoke={(body) =>
        shopApi("/store-api/commerce/tasks/invoke", body, cart?.token)
      }
    />
  );
  if (
    !surface.tasks.some((t) =>
      t.actions.some((a) => a.operation === "commerce.offers.list"),
    )
  )
    return render();
  return <CommercialOffers {...{ surface, tenant, locale, channel, render }} />;
}
