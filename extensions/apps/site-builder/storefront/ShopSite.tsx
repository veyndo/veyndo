/** Standard-shop routing is an app mount; commerce products, cart, account and checkout keep their original owners. */
import { contentText } from "../../../../frontend/src/shared/i18n/content-language";
import { Component, useEffect, type ReactNode } from "react";
import { useAppRegistry } from "../../../../frontend/src/shared/apps/AppSurfaces";
import { useStorefront } from "../../../../frontend/src/storefront/shell/StorefrontContext";
import { productURL } from "../../../../components/catalog/ui/storefront/catalog/product-url";
import { effectivePages, inheritedTheme, explicitTheme } from "../model";
import SiteRenderer, { isGlobal } from "../Renderer";
import { useEditorText } from "../studio/editor-i18n";
import CollectionView from "../../../../frontend/src/storefront/shell/CollectionView";
import { commercePage, layoutKind } from "../commerce-layout";
import { usePublishedSite } from "./PublishedSite";
import usePageProducts from "../usePageProducts";
import { MediaScope } from "../site-media";
import {
  shopApi,
  getContentLocale,
  type Product,
} from "../../../../frontend/src/shared/api/shop-api";
function safeSlug(value: string) {
  try {
    return decodeURIComponent(value);
  } catch {
    return "";
  }
}
// Keep failures local to one cart and experiment. The control mounts afresh,
// including product selection, document title and SEO effects.
export class RolloutBoundary extends Component<{
  children: ReactNode;
  control: ReactNode;
}> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  render() {
    return this.state.failed ? this.props.control : this.props.children;
  }
}
export default function ShopSite({ fallback }: { fallback: ReactNode }) {
  const c = useStorefront();
  const exp = c.experience;
  if (
    !exp?.canaryPercent ||
    !exp.pages ||
    exp.variant !== "page:" + exp.pages.treatment
  )
    return <ShopPage fallback={fallback} />;
  return (
    <RolloutBoundary
      key={JSON.stringify([
        c.shopTenant,
        c.salesChannel,
        c.cart?.id,
        exp.experimentId,
      ])}
      control={<ShopPage fallback={fallback} control />}
    >
      <ShopPage fallback={fallback} limited />
    </RolloutBoundary>
  );
}
function ShopPage({
  fallback,
  control,
  limited,
}: {
  fallback: ReactNode;
  control?: boolean;
  limited?: boolean;
}) {
  const registry = useAppRegistry(),
    c = useStorefront(),
    t = useEditorText(),
    language = getContentLocale();
  const { pages, loaded, error, available } = usePublishedSite();
  const visible = effectivePages(pages, c.salesChannel),
    slug = c.appPath.startsWith("#page/")
      ? safeSlug(c.appPath.slice(6))
      : "home";
  const shown = (wanted: string) =>
    visible.find((p) => p.slug === wanted && !layoutKind(p) && !isGlobal(p));
  // A running page experiment shows the assigned variant in place of the control page; a variant that is not live falls back to the control.
  const arms = c.experience?.pages,
    assigned =
      !control &&
      arms &&
      slug === arms.control &&
      shown(arms.control) &&
      c.experience?.variant === `page:${arms.treatment}`
        ? shown(arms.treatment)
        : undefined;
  const page = assigned ?? shown(slug),
    theme = {
      ...inheritedTheme(pages, c.salesChannel),
      ...explicitTheme(page?.theme),
    };
  const selection = usePageProducts(
    page,
    c.products,
    `${c.shopTenant}:${c.salesChannel}:${language}:${c.cart?.token}:${c.cart?.revision}`,
    async (ids) =>
      (
        await shopApi<{ elements: Product[] }>(
          "/store-api/product",
          { ids, limit: 100 },
          c.cart?.token,
        )
      ).elements,
  );
  useEffect(() => {
    if (!page) return;
    const previousTitle = document.title;
    document.title = `${contentText(page.title, language, registry.mainLocale)} · ${c.company.brandName || c.shopTenant}`;
    let meta = document.querySelector<HTMLMetaElement>(
      'meta[name="description"]',
    );
    const existed = !!meta,
      oldDescription = meta?.content;
    if (!meta) {
      meta = document.createElement("meta");
      meta.name = "description";
      document.head.append(meta);
    }
    meta.content = contentText(
      page.seo?.description ?? {},
      language,
      registry.mainLocale,
    );
    return () => {
      if (existed) meta!.content = oldDescription ?? "";
      else meta!.remove();
      document.title = previousTitle;
    };
  }, [page, language, registry.mainLocale, c.salesChannel]);
  if (limited && assigned && selection.error)
    throw new Error("Variant catalogue unavailable");
  if (!available) return fallback;
  if (!loaded)
    return (
      <p className="site-empty" role="status">
        {c.s("loading")}
      </p>
    );
  // A category address always shows the native listing for that category, designed or not.
  if (
    c.appPath.startsWith("#collection/") ||
    (slug === "home" &&
      c.appPath === "#collection" &&
      commercePage(pages, c.salesChannel, "category"))
  )
    return (
      <main className="shop-content">
        <CollectionView />
      </main>
    );
  if (!page)
    return c.appPath.startsWith("#page/") ? (
      <p className="site-empty" role="alert">
        {t("unavailable")}
      </p>
    ) : error ? (
      <>
        <p role="alert">{t("unavailable")}</p>
        {fallback}
      </>
    ) : (
      fallback
    );
  return (
    <MediaScope.Provider value={{ shop: c.shopTenant }}>
      <main>
        {selection.error && <p role="alert">{t("unavailable")}</p>}
        <SiteRenderer
          page={page}
          pages={visible}
          products={selection.products}
          theme={theme}
          language={language}
          mainLocale={registry.mainLocale}
          channel={c.salesChannel}
          request={registry.request}
          onProduct={(id) => {
            const product = selection.products.find((p) => p.id === id);
            if (product) location.href = productURL(product);
          }}
          onAdd={(id, quantity = 1) => {
            const p = selection.products.find((p) => p.id === id);
            if (p) void c.add(p.id, quantity);
          }}
        />
      </main>
    </MediaScope.Provider>
  );
}
